use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt;

use super::ide::Ide;

#[gpui_kit::test]
fn go_to_file(cx: &mut TestAppContext) {
    let mut ide = Ide::new(cx);
    ide.press("secondary-shift-o");
    ide.input("main:3");
    ide.press("enter");
    assert_eq!(ide.current(), Some(("src/main.rs".into(), "".into(), 3)));

    ide.press("secondary-l");
    ide.input("2");
    ide.press("enter");
    assert_eq!(ide.current(), Some(("src/main.rs".into(), "".into(), 2)));

    ide.press("secondary-shift-o");
    ide.press("escape");
    ide.input("x");
    assert_eq!(ide.unsaved(), 1);

    // Enter can come before the files are read.
    ide.update(|window, cx| {
        window.press("secondary-shift-o", cx);
        window.render_frame(cx);
        window.input("notes", cx);
        window.press("enter", cx);
    });
    ide.settle();
    ide.press("enter");
    assert_eq!(ide.current(), Some(("notes.txt".into(), "".into(), 1)));
}

#[gpui_kit::test]
fn text_search_fallback(cx: &mut TestAppContext) {
    let mut ide = Ide::new(cx);
    ide.click("Go to file");
    ide.input("needle");
    ide.press("enter");
    ide.press("enter");
    assert_eq!(
        ide.current(),
        Some(("src/main.rs".into(), "needle".into(), 3))
    );
}

#[gpui_kit::test]
fn folder_search(cx: &mut TestAppContext) {
    let mut ide = Ide::new(cx);
    ide.click("README.md");
    ide.press("secondary-shift-f");
    ide.input("needle");
    ide.press("enter");
    assert_eq!(
        ide.current(),
        Some(("src/main.rs".into(), "needle".into(), 3))
    );

    ide.press("secondary-shift-f");
    ide.press("enter");
    assert_eq!(ide.current().unwrap().1, "needle");

    // What is still listed for the last query is not a choice.
    ide.press("secondary-shift-f");
    ide.update(|window, cx| {
        window.press("secondary-a", cx);
        window.input("Notes", cx);
        window.press("enter", cx);
    });
    ide.settle();
    ide.press("enter");
    assert_eq!(ide.current(), Some(("notes.txt".into(), "Notes".into(), 1)));
}
