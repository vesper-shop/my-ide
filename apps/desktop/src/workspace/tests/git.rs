use gpui_kit::component::WindowExt;
use gpui_kit::test::{TestQueryExt, TestWindowExt};
use gpui_kit::{TestAppContext, px};

use super::ide::{END, Ide};
use crate::actions;

#[gpui_kit::test]
fn commit(cx: &mut TestAppContext) {
    let mut ide = Ide::new(cx);
    ide.press("secondary-shift-k");
    ide.press("secondary-9");
    assert_eq!(ide.update(|window, cx| window.notifications(cx).len()), 2);
    ide.init_repository();
    std::fs::write(ide.root.join("notes.txt"), "Other notes\n").unwrap();
    ide.open("src/main.rs");
    ide.press(END);
    ide.input("// new");
    assert_eq!(ide.changed(), ["// new"]);
    ide.press("secondary-s");
    ide.press("secondary-k");
    let row = ide.update(|window, _| window.find_by_label("notes.txt").bounds());
    assert!(row.size.width > px(200.0), "{row:?}");
    ide.click("Commit notes.txt");
    ide.input("Second");
    ide.press("secondary-enter");
    ide.settle();
    assert_eq!(ide.git(&["log", "--format=%s"]), "Second\nFirst\n");
    assert_eq!(ide.git(&["diff", "--name-only"]), "notes.txt\n");

    ide.press("secondary-w");
    assert_eq!(ide.current().unwrap().0, "src/main.rs");
    assert!(ide.changed().is_empty());
}

#[gpui_kit::test]
fn history_before_commits(cx: &mut TestAppContext) {
    let mut ide = Ide::new(cx);
    ide.git(&["init", "--quiet", "--initial-branch=main"]);
    ide.reactivate();
    ide.press("secondary-9");
    ide.settle();
    assert!(ide.has("Uncommitted changes"));
    assert_eq!(ide.compared().len(), 3);
}

#[gpui_kit::test]
fn long_branch_name(cx: &mut TestAppContext) {
    let mut ide = Ide::new(cx);
    ide.init_repository();
    let branch = "feature/a-name-that-is-longer-than-the-sidebar-is-wide";
    ide.git(&["switch", "--quiet", "--create", branch]);
    std::fs::write(ide.root.join("notes.txt"), "Other\n").unwrap();
    ide.reactivate();
    ide.update(|window, _| {
        let branch = window.find("branch").bounds();
        let history = window.find_by_label("Changes and history").bounds();
        assert!(branch.right() <= history.left(), "{branch:?} {history:?}");
    });
}

#[gpui_kit::test]
fn commit_behind_tab(cx: &mut TestAppContext) {
    let mut ide = Ide::new(cx);
    ide.init_repository();
    ide.open("notes.txt");
    ide.input("My ");
    ide.press("secondary-s");
    assert_eq!(ide.changed(), ["My Notes\n"]);
    ide.open("README.md");
    ide.git(&["commit", "--quiet", "--all", "--message=Second"]);
    // Git is not asked again for every switch.
    ide.press("ctrl-tab");
    assert_eq!(ide.changed(), ["My Notes\n"]);
    ide.press("ctrl-tab");
    ide.reactivate();
    ide.press("ctrl-tab");
    assert!(ide.changed().is_empty());
}

#[gpui_kit::test]
fn history(cx: &mut TestAppContext) {
    let mut ide = Ide::new(cx);
    ide.init_repository();
    std::fs::write(ide.root.join("notes.txt"), "Second\n").unwrap();
    ide.git(&["commit", "--quiet", "--all", "--message=Second"]);
    std::fs::write(ide.root.join("README.md"), "# Other\n").unwrap();

    ide.press("secondary-9");
    ide.settle();
    assert!(ide.has("Uncommitted changes"));
    assert_eq!(ide.compared(), ["README.md"]);
    ide.press("down");
    assert_eq!(ide.compared(), ["notes.txt"]);
    ide.click("First");
    assert!(ide.compared().contains(&"src/main.rs".into()));
    ide.press("up");
    assert_eq!(ide.compared(), ["notes.txt"]);
    assert!(ide.has("notes.txt"));
    ide.click("Second");
    assert!(!ide.has("notes.txt"));
    ide.press("down");
    assert!(!ide.has("src/main.rs"));
    ide.click("First");
    assert!(ide.has("src/main.rs"));
    ide.press("enter");
    assert!(!ide.has("src/main.rs"));
    ide.press("enter");
    assert!(ide.has("src/main.rs"));
    ide.input("first");
    assert!(!ide.has("Second"));

    ide.press("secondary-w");
    ide.open("src/main.rs");
    ide.press("secondary-alt-9");
    assert!(ide.has("First"));
    assert!(!ide.has("Second"));
    ide.press("secondary-alt-9");
    assert!(ide.has("notes.txt"));
}

#[gpui_kit::test]
fn conflict(cx: &mut TestAppContext) {
    let mut ide = Ide::new(cx);
    ide.init_repository();
    let notes = ide.root.join("notes.txt");
    ide.click("Switch branch");
    ide.press("enter");
    assert_eq!(ide.git(&["branch", "--show-current"]), "main\n");
    ide.click("Switch branch");
    ide.input("side");
    ide.press("enter");
    assert_eq!(ide.git(&["branch", "--show-current"]), "side\n");
    for (branch, text) in [("side", "Side\n"), ("main", "Main\n")] {
        ide.git(&["switch", "--quiet", branch]);
        std::fs::write(&notes, text).unwrap();
        ide.git(&["commit", "--quiet", "--all", "--message", branch]);
    }

    ide.action(actions::MergeBranch);
    ide.press("enter");
    ide.press("secondary-enter");
    assert!(ide.has("Continue merge"));
    ide.action(actions::Abort);
    ide.answer("Abort");
    assert_eq!(std::fs::read_to_string(&notes).unwrap(), "Main\n");

    ide.action(actions::MergeBranch);
    ide.press("enter");
    std::fs::write(&notes, "Both\n").unwrap();
    ide.press("secondary-enter");
    let subjects = ide.git(&["log", "--format=%s", "--first-parent"]);
    assert_eq!(subjects, "Merge branch 'side'\nmain\nFirst\n");
}

#[gpui_kit::test]
fn discard(cx: &mut TestAppContext) {
    let mut ide = Ide::new(cx);
    ide.init_repository();
    std::fs::write(ide.root.join("notes.txt"), "Other\n").unwrap();
    std::fs::write(ide.root.join("new.txt"), "New\n").unwrap();
    ide.press("secondary-k");
    ide.click("Commit new.txt");
    ide.press("secondary-alt-z");
    ide.answer("Cancel");
    assert_eq!(
        ide.git(&["status", "--short"]),
        " M notes.txt\n?? new.txt\n"
    );
    ide.press("secondary-alt-z");
    ide.answer("Discard");
    assert_eq!(ide.git(&["status", "--short"]), "?? new.txt\n");
}
