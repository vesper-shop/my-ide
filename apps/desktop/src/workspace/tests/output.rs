use gpui_kit::TestAppContext;

use super::ide::{END, Ide};

#[gpui_kit::test]
fn gutter_run(cx: &mut TestAppContext) {
    let mut ide = Ide::new(cx);
    std::fs::write(ide.root.join("run.sh"), "#!/bin/sh\necho one\nexit 3").unwrap();
    ide.open("run.sh");
    ide.press(END);
    ide.press("backspace");
    ide.input("4");
    ide.run_line(0);
    assert_eq!(ide.program_output("Exit code 4"), "one\n");
    assert_eq!(ide.unsaved(), 0);

    ide.press("ctrl-r");
    assert_eq!(ide.program_output("Exit code 4"), "one\n");
}

#[gpui_kit::test]
fn stopped_run(cx: &mut TestAppContext) {
    let mut ide = Ide::new(cx);
    std::fs::write(ide.root.join("Makefile"), "serve:\n\t@echo up; sleep 60\n").unwrap();
    ide.reactivate();
    ide.press("ctrl-alt-r");
    ide.input("serve");
    ide.press("enter");
    ide.program_output("Running");
    ide.press("secondary-f2");
    ide.program_output("Stopped");
}

#[gpui_kit::test]
fn long_output(cx: &mut TestAppContext) {
    let mut ide = Ide::new(cx);
    let pause = |file| format!("until [ -e {file} ]; do sleep 0.1; done\n");
    let script = [
        "#!/bin/sh\nseq 6000\n",
        &pause("more"),
        "seq 6001 10500\n",
        &pause("rest"),
        "seq 10501 30000",
    ];
    std::fs::write(ide.root.join("run.sh"), script.concat()).unwrap();
    ide.open("run.sh");
    ide.press("ctrl-r");
    ide.wait_for_output(|_, text| text.ends_with("\n6000\n"));
    ide.scroll("Output", 5.0);
    let read = ide.visible_output();
    assert!(!read.contains(&"6000".into()), "{read:?}");

    std::fs::write(ide.root.join("more"), "").unwrap();
    let kept = ide.wait_for_output(|_, text| text.ends_with("\n10500\n"));
    assert!(!kept.contains("\n1000\n"));
    assert_eq!(ide.visible_output(), read);

    ide.scroll("Output", -10000.0);
    std::fs::write(ide.root.join("rest"), "").unwrap();
    ide.program_output("Finished");
    assert!(ide.visible_output().contains(&"30000".into()));
}

#[gpui_kit::test]
fn hidden_output(cx: &mut TestAppContext) {
    let mut ide = Ide::new(cx);
    ide.press("secondary-4");
    ide.click("Output");
    ide.click("Hide output");
    assert!(!ide.has("Output"));
    ide.press("secondary-4");
    assert!(ide.has("Output"));
}

#[gpui_kit::test]
fn chosen_run(cx: &mut TestAppContext) {
    let mut ide = Ide::new(cx);
    let makefile = "first:\n\t@echo one\nsecond:\n\t@echo two\n";
    std::fs::write(ide.root.join("Makefile"), makefile).unwrap();
    ide.reactivate();
    ide.click("first");
    ide.click("second");
    assert!(ide.has("second"));
    ide.click("Run");
    assert_eq!(ide.program_output("Finished"), "two\n");
    assert!(ide.has("second"));
}

#[gpui_kit::test]
fn unsaved_run(cx: &mut TestAppContext) {
    let mut ide = Ide::new(cx);
    let file = ide.root.join("run.sh");
    std::fs::write(&file, "#!/bin/sh\n").unwrap();
    ide.open("run.sh");
    ide.input("#");
    std::fs::write(&file, "theirs\n").unwrap();
    ide.press("secondary-z");
    ide.press(END);
    ide.input("true");
    ide.run_line(0);
    ide.answer("Cancel");
    let output = ide.output();
    assert_eq!(ide.cx.update(|cx| output.read(cx).status().to_owned()), "");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "theirs\n");
}
