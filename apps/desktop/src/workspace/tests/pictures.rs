use gpui_kit::TestAppContext;
use gpui_kit::component::WindowExt;
use image::RgbaImage;

use super::ide::Ide;

const DRAWING: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="16"/>"#;

#[gpui_kit::test]
fn picture(cx: &mut TestAppContext) {
    let mut ide = Ide::new(cx);
    let file = ide.root.join("image.png");
    RgbaImage::new(3, 2).save(&file).unwrap();
    ide.open("image.png");
    assert_eq!(ide.note().as_deref(), Some("3 × 2"));
    assert!(!ide.has("Edit"));

    RgbaImage::new(5, 4).save(&file).unwrap();
    ide.reactivate();
    assert_eq!(ide.note().as_deref(), Some("5 × 4"));

    ide.open("notes.txt");
    ide.press("secondary-[");
    assert_eq!(ide.note().as_deref(), Some("5 × 4"));
    ide.press("secondary-w");
    assert_eq!(ide.current().unwrap().0, "notes.txt");
}

#[gpui_kit::test]
fn drawing(cx: &mut TestAppContext) {
    let mut ide = Ide::new(cx);
    std::fs::write(ide.root.join("icon.svg"), DRAWING).unwrap();
    ide.open("icon.svg");
    assert_eq!(ide.note().as_deref(), Some("24 × 16"));

    ide.click("Edit");
    assert_eq!(ide.note().as_deref(), Some("1:1"));
    ide.input("<");
    ide.click("Preview");
    assert_eq!(ide.note(), None);
    ide.press("secondary-/");
    ide.press("backspace");
    ide.press("secondary-/");
    assert_eq!(ide.note().as_deref(), Some("24 × 16"));
    assert_eq!(ide.unsaved(), 0);
}

#[gpui_kit::test]
fn unknown_format(cx: &mut TestAppContext) {
    let mut ide = Ide::new(cx);
    std::fs::write(ide.root.join("data.bin"), b"\x00\xff").unwrap();
    ide.open("data.bin");
    assert_eq!(ide.current(), None);
    ide.click("Open with Default App");
    assert_eq!(ide.cx.opened_path(), Some(ide.root.join("data.bin")));
    assert_eq!(ide.update(|window, cx| window.notifications(cx).len()), 0);
}
