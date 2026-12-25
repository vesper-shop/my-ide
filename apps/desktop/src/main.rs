#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod actions;
mod assets;
mod editor;
mod theme;
mod update;
mod web;
mod windows;
mod workspace;

use std::path::PathBuf;
use std::sync::Arc;

use gpui_kit::*;
use url::Url;

use crate::workspace::Recent;

fn main() {
    let paths: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let Some(config) = dirs::config_dir() else {
        return eprintln!("IDE needs a home directory to keep its recent folders in.");
    };
    let recent = Recent::new(config.join("my-ide").join("recent.json"));

    // Finder opens files with an Apple Event, not arguments; it can arrive before the window.
    let (opened, requests) = async_channel::unbounded::<Vec<PathBuf>>();
    let app = gpui_kit::application()
        .with_assets(assets::AppAssets)
        .with_http_client(Arc::new(web::Web::new()))
        .with_quit_mode(QuitMode::LastWindowClosed);
    app.on_open_urls(move |urls| {
        let urls = urls.iter().filter_map(|url| Url::parse(url).ok());
        let paths = urls.filter_map(|url| url.to_file_path().ok()).collect();
        // The receiver lives as long as the app.
        let _ = opened.try_send(paths);
    });
    app.run(move |cx| {
        gpui_kit::init(cx);
        theme::init(cx);
        actions::init(cx);
        windows::init(recent, cx);
        cx.spawn(async move |cx| {
            if let Err(error) = cx.update(windows::create).await {
                eprintln!("IDE could not open its window: {error}");
                return cx.update(|cx| cx.quit());
            }
            cx.update(update::init);
            cx.update(|cx| windows::open(paths, cx)).await;
            while let Ok(paths) = requests.recv().await {
                cx.update(|cx| windows::open(paths, cx)).await;
            }
        })
        .detach();
        cx.activate(true);
    });
}
