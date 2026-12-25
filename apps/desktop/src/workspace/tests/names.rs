use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::TestAppContext;

use super::ide::Ide;

const CODE: &str = "struct Tab;

fn open(tab: Tab) {
    close(tab);
}

fn close(tab: Tab) {}
";

#[gpui_kit::test]
fn declarations_and_usages(cx: &mut TestAppContext) {
    let mut ide = Ide::new(cx);
    std::fs::write(ide.root.join("src/tab.rs"), CODE).unwrap();
    std::fs::write(ide.root.join("src/main.rs"), "fn main() { open(tab()) }\n").unwrap();
    ide.open("src/main.rs");
    let at = |path: &str, line| Some((path.to_string(), String::new(), line));

    ide.caret("open");
    ide.press("secondary-b");
    assert_eq!(ide.current(), at("src/tab.rs", 3));
    ide.press("secondary-b");
    assert!(ide.has("fn open(tab: Tab) {"));
    ide.input("main");
    ide.press("enter");
    assert_eq!(ide.current(), at("src/main.rs", 1));

    ide.press("secondary-[");
    assert_eq!(ide.current(), at("src/tab.rs", 3));
    ide.press("secondary-[");
    assert_eq!(ide.current(), at("src/main.rs", 1));
    ide.press("secondary-]");
    assert_eq!(ide.current(), at("src/tab.rs", 3));
}

#[gpui_kit::test]
fn name_click(cx: &mut TestAppContext) {
    let mut ide = Ide::new(cx);
    std::fs::write(ide.root.join("src/tab.rs"), CODE).unwrap();
    ide.open("src/tab.rs");
    ide.follow("close(tab);");
    assert_eq!(ide.current(), Some(("src/tab.rs".into(), "".into(), 7)));
}

#[gpui_kit::test]
fn moving_pointer(cx: &mut TestAppContext) {
    let mut ide = Ide::new(cx);
    ide.open("src/main.rs");
    ide.update(|window, _| window.activate_window());
    ide.settle();
    let tabs = ide.tabs().unwrap();
    let links = Rc::new(Cell::new(0));
    let found = Rc::clone(&links);
    let _watch = ide.cx.update(|cx| {
        let state = tabs.read(cx).editor(cx).unwrap().state().clone();
        cx.observe(&state, move |_, _| found.set(found.get() + 1))
    });
    for text in ["main", "let", "needle"] {
        ide.point_at(text);
        ide.cx.run_until_parked();
    }
    assert_eq!(links.get(), 0);
    ide.cx.executor().advance_clock(Duration::from_millis(50));
    ide.cx.run_until_parked();
    assert_eq!(links.get(), 1);
}

#[gpui_kit::test]
fn file_structure(cx: &mut TestAppContext) {
    let mut ide = Ide::new(cx);
    std::fs::write(ide.root.join("src/tab.rs"), CODE).unwrap();
    ide.open("src/tab.rs");
    ide.press("secondary-f12");
    ide.input("close");
    ide.press("enter");
    assert_eq!(ide.current(), Some(("src/tab.rs".into(), "".into(), 7)));
}

#[gpui_kit::test]
fn repeated_names(cx: &mut TestAppContext) {
    let mut ide = Ide::new(cx);
    std::fs::write(ide.root.join("src/tab.rs"), CODE).unwrap();
    ide.open("src/tab.rs");
    ide.caret("tab: Tab) {\n");
    // The other function has a variable of its own with this name.
    assert_eq!(ide.repeated(), ["tab", "tab"]);
    ide.caret("Tab;");
    assert_eq!(ide.repeated(), ["Tab", "Tab", "Tab"]);
    ide.caret("struct");
    assert_eq!(ide.repeated(), [""; 0]);
}
