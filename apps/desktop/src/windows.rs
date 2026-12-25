use std::path::{Path, PathBuf};

use gpui_kit::component::{Theme, TitleBar};
use gpui_kit::*;

use crate::actions::{Open, Quit};
use crate::workspace::{Recent, Switched, Workspace};

type Opened = (AnyWindowHandle, Entity<Workspace>);

struct Windows {
    recent: Recent,
    open: Vec<(AnyWindowHandle, WeakEntity<Workspace>)>,
}

impl Global for Windows {}

pub fn init(recent: Recent, cx: &mut App) {
    cx.set_global(Windows {
        recent,
        open: Vec::new(),
    });
    cx.on_action(|_: &Open, cx| {
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: true,
            multiple: true,
            prompt: None,
        });
        cx.spawn(async move |cx| {
            if let Ok(Ok(Some(paths))) = paths.await {
                cx.update(|cx| open(paths, cx)).await;
            }
        })
        .detach();
    });
    // The window that received the keys cannot be updated until they are handled.
    cx.on_action(|_: &Quit, cx| cx.defer(quit));
}

pub fn create(cx: &mut App) -> Task<Result<Opened>> {
    let bounds = WindowBounds::centered(None, size(px(1280.0), px(840.0)), cx);
    let titlebar = TitlebarOptions {
        traffic_light_position: Some(point(px(13.0), px(13.0))),
        ..TitleBar::title_bar_options()
    };
    let options = WindowOptions {
        titlebar: Some(titlebar),
        window_bounds: Some(bounds),
        window_min_size: Some(size(px(640.0), px(400.0))),
        ..TitleBar::window_options()
    };
    let recent = cx.global::<Windows>().recent.clone();
    let created = gpui_kit::open_window(options, cx, move |window, cx| {
        let workspace = cx.new(|cx| Workspace::new(recent, window, cx));
        window
            .observe_window_appearance(|window, cx| Theme::sync_system_appearance(Some(window), cx))
            .detach();
        window
            .subscribe(&workspace, cx, |workspace, Switched(folder), window, cx| {
                switch(folder.clone(), &workspace, window, cx)
            })
            .detach();
        let weak = workspace.downgrade();
        window.on_window_should_close(cx, move |window, cx| {
            let Some(workspace) = weak.upgrade() else {
                return true;
            };
            let unsaved = workspace.read(cx).unsaved(cx);
            if unsaved == 0 {
                return true;
            }
            let answer = discard_prompt(unsaved, "Close", window, cx);
            window
                .spawn(cx, async move |cx| {
                    if answer.await {
                        cx.update(|window, _| window.remove_window()).ok();
                    }
                })
                .detach();
            false
        });
        workspace
    });
    cx.spawn(async move |cx| {
        let (window, workspace) = created.await?;
        cx.update(|cx| {
            let open = &mut cx.global_mut::<Windows>().open;
            open.push((window, workspace.downgrade()));
        });
        Ok((window, workspace))
    })
}

fn all(cx: &mut App) -> Vec<Opened> {
    let open = &mut cx.global_mut::<Windows>().open;
    open.retain(|(_, workspace)| workspace.upgrade().is_some());
    let open = open.iter();
    open.filter_map(|(window, workspace)| Some((*window, workspace.upgrade()?)))
        .collect()
}

pub fn open(paths: Vec<PathBuf>, cx: &mut App) -> Task<()> {
    cx.spawn(async move |cx| {
        for path in paths {
            let path = match path.canonicalize() {
                Ok(path) => path,
                Err(error) => {
                    eprintln!("{}: {error}", path.display());
                    continue;
                }
            };
            let (window, workspace) = match cx.update(|cx| owner(&path, cx)) {
                Some(owner) => owner,
                None => match cx.update(create).await {
                    Ok(created) => created,
                    Err(error) => return eprintln!("IDE could not open a window: {error}"),
                },
            };
            window
                .update(cx, |_, window, cx| {
                    window.activate_window();
                    workspace.update(cx, |workspace, cx| workspace.open(&path, window, cx));
                })
                .ok();
        }
    })
}

/// The window with the folder of `path`, or else one still on its start page.
fn owner(path: &Path, cx: &mut App) -> Option<Opened> {
    let all = all(cx);
    let find = |is_owner: &dyn Fn(&Workspace) -> bool| {
        let mut all = all.iter();
        all.find(|(_, workspace)| is_owner(workspace.read(cx)))
    };
    let owner = find(&|workspace| workspace.owner(path, cx).is_some());
    owner.or_else(|| find(&Workspace::is_empty)).cloned()
}

/// Shows `folder` in this window, unless another one has it.
fn switch(folder: PathBuf, workspace: &Entity<Workspace>, window: &mut Window, cx: &mut App) {
    let mut others = all(cx).into_iter().filter(|(_, other)| other != workspace);
    if others.any(|(_, other)| other.read(cx).owner(&folder, cx).is_some()) {
        return open(vec![folder], cx).detach();
    }
    workspace.update(cx, |workspace, cx| workspace.enter(folder, window, cx));
}

fn quit(cx: &mut App) {
    let unsaved: Vec<_> = all(cx)
        .into_iter()
        .map(|(window, workspace)| (window, workspace.read(cx).unsaved(cx)))
        .filter(|(_, count)| *count > 0)
        .collect();
    let Some((window, _)) = unsaved.first() else {
        return cx.quit();
    };
    let count = unsaved.iter().map(|(_, count)| count).sum();
    let answer = window.update(cx, |_, window, cx| {
        window.activate_window();
        discard_prompt(count, "Quit", window, cx)
    });
    cx.spawn(async move |cx| {
        if let Ok(answer) = answer
            && answer.await
        {
            cx.update(|cx| cx.quit());
        }
    })
    .detach();
}

fn discard_prompt(count: usize, action: &str, window: &mut Window, cx: &mut App) -> Task<bool> {
    let message = match count {
        1 => "A file has unsaved changes.".to_string(),
        _ => format!("{count} files have unsaved changes."),
    };
    let answer = window.prompt(
        PromptLevel::Warning,
        &message,
        Some(&format!("{action} and lose them?")),
        &[action, "Cancel"],
        cx,
    );
    cx.spawn(async move |_| answer.await == Ok(0))
}
