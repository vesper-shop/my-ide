use gpui_kit::TestAppContext;
use gpui_kit::test::TestQueryExt;

use super::ide::Ide;
use crate::actions::REVEAL;

#[gpui_kit::test]
fn file_tree(cx: &mut TestAppContext) {
    let mut ide = Ide::new(cx);
    assert_eq!(ide.current(), None);
    ide.click("README.md");
    assert_eq!(ide.current(), Some(("README.md".into(), "".into(), 1)));
    ide.click("src");
    ide.click("main.rs");
    assert_eq!(ide.current(), Some(("src/main.rs".into(), "".into(), 1)));
    ide.press("ctrl-tab");
    assert_eq!(ide.current().unwrap().0, "README.md");
}

#[gpui_kit::test]
fn file_menu(cx: &mut TestAppContext) {
    let mut ide = Ide::new(cx);
    let file = ide.root.join("src").join("main.rs");
    let copied = |ide: &mut Ide| ide.cx.read_from_clipboard().unwrap().text().unwrap();
    ide.click("src");
    ide.right_click("main.rs");
    ide.click("Copy Path");
    assert_eq!(copied(&mut ide), file.display().to_string());
    ide.right_click("main.rs");
    ide.click("Copy Relative Path");
    assert_eq!(copied(&mut ide).replace('\\', "/"), "src/main.rs");
    ide.right_click("main.rs");
    assert!(ide.has(REVEAL));
    ide.click("Open with Default App");
    assert_eq!(ide.cx.opened_path(), Some(file));
    assert_eq!(ide.current(), None);
}

#[gpui_kit::test]
fn changed_folder(cx: &mut TestAppContext) {
    let mut ide = Ide::new(cx);
    ide.click("src");
    for i in 0..100 {
        std::fs::write(ide.root.join(format!("{i:02}.txt")), "").unwrap();
    }
    ide.reactivate();
    ide.scroll("10.txt", -40.0);
    let place = |ide: &mut Ide| ide.update(|window, _| window.find_by_label("50.txt").bounds());
    let before = place(&mut ide);
    std::fs::rename(ide.root.join("99.txt"), ide.root.join("针.txt")).unwrap();
    ide.reactivate();
    assert_eq!(place(&mut ide), before);

    std::fs::rename(ide.root.join("src"), ide.root.join("code")).unwrap();
    ide.scroll("50.txt", 1000.0);
    ide.reactivate();
    assert!(ide.has("code") && !ide.has("src") && !ide.has("main.rs"));
}

#[gpui_kit::test]
fn external_changes(cx: &mut TestAppContext) {
    let mut ide = Ide::new(cx);
    ide.open("notes.txt");
    let file = ide.root.join("notes.txt");

    std::fs::write(&file, "theirs\n").unwrap();
    ide.reactivate();
    assert_eq!(ide.text(), "theirs\n");
    assert_eq!(ide.unsaved(), 0);

    ide.input("mine ");
    std::fs::write(&file, "theirs again\n").unwrap();
    ide.reactivate();
    assert_eq!(ide.text(), "mine theirs\n");
    ide.press("secondary-s");
    ide.answer("Cancel");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "theirs again\n");
    ide.press("secondary-s");
    ide.answer("Overwrite");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "mine theirs\n");
    assert_eq!(ide.unsaved(), 0);
}

#[gpui_kit::test]
fn unsaved_changes(cx: &mut TestAppContext) {
    let mut ide = Ide::new(cx);
    ide.open("notes.txt");
    ide.input("New ");
    assert_eq!(ide.unsaved(), 1);
    ide.press("secondary-w");
    ide.answer("Cancel");
    ide.press("secondary-q");
    ide.answer("Cancel");
    assert_eq!(ide.unsaved(), 1);

    ide.press("secondary-w");
    ide.answer("Save");
    assert_eq!(ide.current(), None);
    let saved = std::fs::read_to_string(ide.root.join("notes.txt")).unwrap();
    assert_eq!(saved, "New Notes\n");
}

#[gpui_kit::test]
fn discarded_changes(cx: &mut TestAppContext) {
    let mut ide = Ide::new(cx);
    ide.open("notes.txt");
    ide.input("New ");
    ide.press("secondary-w");
    ide.answer("Don't Save");
    assert_eq!(ide.current(), None);
    let saved = std::fs::read_to_string(ide.root.join("notes.txt")).unwrap();
    assert_eq!(saved, "Notes\n");
}

#[gpui_kit::test]
fn same_file_names(cx: &mut TestAppContext) {
    let mut ide = Ide::new(cx);
    std::fs::write(ide.root.join("src/README.md"), "").unwrap();
    ide.open("src/README.md");
    ide.press("secondary-1");
    assert!(ide.has("README.md"));
    ide.open("README.md");
    assert!(ide.has("README.md — src"));
    ide.press("ctrl-shift-tab");
    assert_eq!(ide.current().unwrap().0, "src/README.md");
}

#[gpui_kit::test]
fn many_tabs(cx: &mut TestAppContext) {
    let mut ide = Ide::new(cx);
    for number in 0..20 {
        let name = format!("src/module_{number}.rs");
        std::fs::write(ide.root.join(&name), "").unwrap();
        ide.open(&name);
    }
    ide.press("secondary-1");
    let [tab, run] = ["module_19.rs", "Run"]
        .map(|label| ide.update(|window, _| window.find_by_label(label).bounds()));
    assert!(tab.right() <= run.left());
    assert!(run.right() <= ide.update(|window, _| window.viewport_size().width));
}
