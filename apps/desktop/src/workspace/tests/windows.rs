use gpui_kit::test::TestWindowExt;
use gpui_kit::{TestAppContext, VisualTestContext};

use super::ide::Ide;
use crate::windows;

fn title(ide: &Ide) -> String {
    let mut window = VisualTestContext::from_window(ide.window, ide.cx);
    window.window_title().unwrap()
}

#[gpui_kit::test]
fn project_switch(cx: &mut TestAppContext) {
    let mut ide = Ide::new(cx);
    let other = ide.root.with_file_name("other");
    std::fs::create_dir(&other).unwrap();
    let workspace = ide.workspace.clone();
    ide.cx
        .update(|cx| workspace.read(cx).recent.push(&other).unwrap());
    ide.open("notes.txt");
    ide.input("New ");

    ide.click("project");
    ide.input("other");
    ide.press("enter");
    assert_eq!(ide.shown_root(), other);
    assert_eq!(ide.unsaved(), 1);
    ide.press("secondary-w");
    ide.answer("Cancel");

    ide.press("secondary-alt-o");
    ide.input("project");
    ide.press("enter");
    assert_eq!(ide.shown_root(), ide.root);
    assert_eq!(ide.current().unwrap().0, "notes.txt");
    assert_eq!(ide.cx.windows().len(), 1);

    // A folder that another window has stays there.
    ide.open("src");
    ide.press("secondary-alt-o");
    ide.input("src");
    ide.press("enter");
    assert_eq!(ide.shown_root(), ide.root);
    assert_eq!(ide.cx.windows().len(), 2);
}

#[gpui_kit::test]
fn window_per_folder(cx: &mut TestAppContext) {
    let mut ide = Ide::new(cx);
    ide.open("src/main.rs");
    assert_eq!(ide.cx.windows().len(), 1);
    ide.open("src");
    assert_eq!(ide.cx.windows().len(), 2);
    ide.open("src");
    assert_eq!(ide.cx.windows().len(), 2);

    // The file is in both folders.
    std::fs::write(ide.root.join("src/lib.rs"), "").unwrap();
    ide.open("src/lib.rs");
    assert_eq!(ide.current().unwrap().0, "src/main.rs");
}

#[gpui_kit::test]
fn start_page(cx: &mut TestAppContext) {
    let mut ide = Ide::new(cx);
    let created = ide.cx.update(windows::create);
    let created = ide.cx.foreground_executor().block_test(created).unwrap();
    (ide.window, ide.workspace) = created;
    ide.settle();
    assert!(ide.folder().is_none());
    assert_eq!(title(&ide), "IDE");
    ide.click("project");
    assert_eq!(ide.shown_root(), ide.root);
    assert_eq!(title(&ide), "project");

    let start = ide.cx.update(windows::create);
    let (start, _) = ide.cx.foreground_executor().block_test(start).unwrap();
    ide.window = start;
    ide.update(|window, cx| window.press("secondary-w", cx));
    ide.cx.run_until_parked();
    assert!(!ide.cx.windows().contains(&start));
}

#[gpui_kit::test]
fn small_window(cx: &mut TestAppContext) {
    let mut ide = Ide::new(cx);
    let workspace = ide.workspace.clone();
    let recent = ide.cx.update(|cx| workspace.read(cx).recent.clone());
    for i in 0..10 {
        let folder = ide.root.with_file_name(format!("folder {i}"));
        std::fs::create_dir(&folder).unwrap();
        recent.push(&folder).unwrap();
    }
    ide.resize(640.0, 400.0);
    ide.press("secondary-alt-o");
    ide.press("up");
    assert!(ide.is_inside("Open…"));

    let created = ide.cx.update(windows::create);
    let created = ide.cx.foreground_executor().block_test(created).unwrap();
    (ide.window, ide.workspace) = created;
    ide.resize(640.0, 400.0);
    assert!(ide.is_inside("folder 9"));
    ide.scroll("folder 5", -100.0);
    assert!(ide.is_inside("Open…"));
}

#[gpui_kit::test]
fn sidebar_toggle(cx: &mut TestAppContext) {
    let mut ide = Ide::new(cx);
    assert!(ide.has("src"));
    ide.press("secondary-1");
    assert!(!ide.has("src"));
    ide.click("Toggle sidebar");
    assert!(ide.has("src"));

    // The keys went to the tree that is hidden now.
    ide.click("src");
    ide.press("secondary-1");
    ide.press("secondary-1");
    assert!(ide.has("src"));
}

#[cfg(not(target_os = "macos"))]
#[gpui_kit::test]
fn menu_button(cx: &mut TestAppContext) {
    let mut ide = Ide::new(cx);
    ide.open("notes.txt");
    ide.input("My ");
    for label in ["Menu", "File", "Save"] {
        ide.click(label);
    }
    assert_eq!(ide.unsaved(), 0);
    ide.input("own ");
    assert_eq!(ide.text(), "My own Notes\n");
    ide.press("secondary-1");
    assert!(!ide.has("Git"));
    ide.click("Menu");
    assert!(ide.has("Git"));
}
