use gpui_kit::test::{TestQueryExt, TestWindowExt};
use gpui_kit::{TestAppContext, point, px};

use super::ide::{END, Ide, START};

#[gpui_kit::test]
fn markdown(cx: &mut TestAppContext) {
    let mut ide = Ide::new(cx);
    ide.open("README.md");
    ide.input("x");
    assert_eq!(ide.unsaved(), 0);
    ide.press("secondary-/");
    ide.input("x");
    assert_eq!(ide.text(), "x# Project\n");
    ide.press("secondary-/");
    ide.input("x");
    assert_eq!(ide.text(), "x# Project\n");

    ide.click("Edit");
    ide.input("y");
    assert_eq!(ide.text(), "xy# Project\n");
    ide.click("Preview");
    assert!(ide.has("Edit"));

    // A place to go to is one in the source.
    ide.press("secondary-l");
    ide.input("2");
    ide.press("enter");
    ide.input("x");
    assert_eq!(ide.text(), "xy# Project\nx");
}

#[gpui_kit::test]
fn scroll(cx: &mut TestAppContext) {
    let mut ide = Ide::new(cx);
    ide.open_prose();
    let text = ide.rendered("Part 1").unwrap();
    let edit = ide.update(|window, _| window.find_by_label("Edit").bounds().center());
    for position in [text, point(edit.x, text.y)] {
        ide.scroll_at(position, -40.0);
        assert_eq!(ide.rendered("Part 1"), None);
        ide.scroll_at(position, 40.0);
        assert_eq!(ide.rendered("Part 1"), Some(text));
    }

    ide.press("down");
    assert_eq!(
        ide.rendered("Part 1"),
        Some(text - point(px(0.0), px(28.0)))
    );
    ide.press("up");
    for (forward, back) in [
        ("pagedown", "pageup"),
        ("space", "shift-space"),
        ("end", "home"),
    ] {
        ide.press(forward);
        assert_eq!(ide.rendered("Part 1"), None);
        ide.press(back);
        assert_eq!(ide.rendered("Part 1"), Some(text));
    }
}

#[gpui_kit::test]
fn place(cx: &mut TestAppContext) {
    let mut ide = Ide::new(cx);
    ide.open("notes.txt");
    ide.open_prose();
    ide.press("pagedown");
    ide.press("pagedown");
    let part = (2..=40).map(|part| format!("Part {part}\n"));
    let part = part.into_iter().find(|part| ide.rendered(part).is_some());
    let part = part.unwrap();
    let place = ide.rendered(&part);

    ide.press("ctrl-tab");
    ide.press("ctrl-tab");
    assert_eq!(ide.rendered(&part), place);

    let file = ide.root.join("long.md");
    let text = std::fs::read_to_string(&file).unwrap();
    std::fs::write(&file, format!("{text}\nAppended\n\nTwice\n")).unwrap();
    ide.reactivate();
    std::fs::write(&file, text.replace("Last", "Changed\n\nLast")).unwrap();
    ide.reactivate();
    assert_eq!(ide.rendered(&part), place);

    ide.press("secondary-/");
    assert!(ide.current().unwrap().2 > 1);
    ide.input("New ");
    ide.press("secondary-/");
    assert_eq!(ide.rendered(&part).map(|at| at.y), place.map(|at| at.y));
    assert!(ide.rendered("New ").is_some());

    ide.press("secondary-/");
    ide.press(END);
    ide.input(&format!("{}End\n\n```\n```\n", "Text\n\n".repeat(40)));
    ide.update(|window, cx| {
        window.press("secondary-/", cx);
        // This frame comes before the text is parsed.
        window.simulate_next_frame(cx);
    });
    ide.settle();
    assert!(ide.rendered("End").is_some());

    ide.press("secondary-/");
    ide.press(START);
    ide.update(|window, cx| {
        window.press("secondary-/", cx);
        window.press("secondary-/", cx);
    });
    assert_eq!(ide.current().unwrap().2, 1);
}

#[gpui_kit::test]
fn links(cx: &mut TestAppContext) {
    let mut ide = Ide::new(cx);
    let filler = "Text\n\n".repeat(100);
    let guide = format!("{filler}## Usage\n\n[back](../long.md#part-30)\n");
    std::fs::write(ide.root.join("src/guide.md"), guide).unwrap();
    ide.open_prose();

    ide.click_rendered("hirty");
    assert!(ide.rendered("Part 30").is_some());
    ide.press("secondary-[");
    assert_eq!(ide.rendered("Part 30"), None);
    ide.click_rendered("ame]");
    assert!(ide.rendered("Last").is_some());
    ide.press("secondary-[");

    ide.click_rendered("uide]");
    assert_eq!(ide.current().unwrap().0, "src/guide.md");
    ide.click_rendered("ack]");
    assert_eq!(ide.current().unwrap().0, "long.md");
    assert!(ide.rendered("Part 30").is_some());

    std::fs::write(ide.root.join("src/guide.md"), "Short\n").unwrap();
    ide.reactivate();
    ide.press("secondary-[");
    assert!(ide.rendered("Short").is_some());
}

#[gpui_kit::test]
fn metadata(cx: &mut TestAppContext) {
    let mut ide = Ide::new(cx);
    let text = "---\nname: a\ndescription: b\n---\n\n# Title\n";
    std::fs::write(ide.root.join("skill.md"), text).unwrap();
    ide.open("skill.md");
    let [name, description] = ["name", "description"].map(|key| ide.rendered(key).unwrap());
    assert_eq!(name.x, description.x);
}
