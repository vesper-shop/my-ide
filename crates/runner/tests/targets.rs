use std::path::Path;

use runner::{Target, project_targets, targets};
use tempfile::TempDir;

fn folder(files: &[(&str, &str)]) -> TempDir {
    let folder = tempfile::tempdir().unwrap();
    for (path, text) in files {
        let path = folder.path().join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    folder
}

fn commands(targets: &[Target]) -> Vec<(usize, String)> {
    let targets = targets.iter();
    targets
        .map(|target| (target.line, target.command.join(" ")))
        .collect()
}

fn found(file: &str, text: &str) -> Vec<(usize, String)> {
    commands(&targets(&Path::new("/project").join(file), text))
}

#[test]
fn rust_binaries() {
    let folder = folder(&[("app/Cargo.toml", ""), ("app/src/main.rs", "")]);
    let package = folder.path().join("app");
    let main = "use a::b;\n\nfn main() {\n    fn main() {}\n}\n";
    let run = |file: &str| targets(&package.join(file), main);

    let own = run("src/main.rs");
    assert_eq!(commands(&own), [(2, "cargo run".into())]);
    assert_eq!((own[0].name.as_str(), &own[0].folder), ("app", &package));
    assert_eq!(
        commands(&run("src/bin/tool.rs")),
        [(2, "cargo run --bin tool".into())]
    );
    assert_eq!(
        commands(&run("examples/demo/main.rs")),
        [(2, "cargo run --example demo".into())]
    );
    assert_eq!(run("build.rs"), []);
    assert_eq!(targets(&folder.path().join("loose.rs"), main), []);
}

#[test]
fn rust_tests() {
    let folder = folder(&[("Cargo.toml", "")]);
    let text = "#[test]\n#[ignore]\nfn plain() {}\n\n    #[tokio::test(flavor = \"x\")]\n    \
                pub async fn nested() {}\n\nfn helper() {}\n#[cfg(test)]\nfn other() {}\n";
    let found = targets(&folder.path().join("src/lib.rs"), text);
    assert_eq!(
        commands(&found),
        [
            (2, "cargo test plain".into()),
            (5, "cargo test nested".into())
        ]
    );
}

#[test]
fn package_managers() {
    let text = "{\n  \"name\": \"web\",\n  \"scripts\": {\n    \"dev\": \"vite\",\n    \
                \"build:docs\": \"vp build\"\n  },\n  \"dependencies\": {\n    \"vite\": \"8\"\n  }\n}\n";
    assert_eq!(
        found("package.json", text),
        [(3, "npm run dev".into()), (4, "npm run build:docs".into())]
    );
    let folder = folder(&[("pnpm-lock.yaml", ""), ("apps/web/package.json", text)]);
    let nested = targets(&folder.path().join("apps/web/package.json"), text);
    assert_eq!(nested[0].command, ["pnpm", "run", "dev"]);
}

#[test]
fn package_scripts() {
    let empty = "{\n  \"scripts\": {},\n  \"dependencies\": {\n    \"vite\": \"8\"\n  }\n}\n";
    assert_eq!(found("package.json", empty), []);
    let line = "{\n  \"scripts\": { \"dev\": \"echo }\", \"build\": \"vp build\" }\n}\n";
    assert_eq!(
        found("package.json", line),
        [(1, "npm run dev".into()), (1, "npm run build".into())]
    );
    assert_eq!(found("package.json", "{ \"scripts\": {"), []);
}

#[test]
fn task_files() {
    let mise = "[tools]\nrust = \"latest\"\n\n[tasks.test]\nrun = \"x\"\n\n[tasks.\"dev:docs\"]\n\
                [tasks.test.env]\n";
    assert_eq!(
        found("mise.toml", mise),
        [(3, "mise run test".into()), (6, "mise run dev:docs".into())]
    );
    let make = ".PHONY: all\nCC := clang\nall: main.o\n\tcc: x\nmain.o: main.c\n# note: this\n";
    assert_eq!(
        found("Makefile", make),
        [(2, "make all".into()), (4, "make main.o".into())]
    );
}

#[test]
fn go_and_scripts() {
    let test = "func TestTotal(t *testing.T) {\n}\nfunc helper() {}\n";
    assert_eq!(
        found("a_test.go", test),
        [(0, "go test -run TestTotal .".into())]
    );
    assert_eq!(
        found("main.go", "package main\nfunc main() {\n"),
        [(1, "go run .".into())]
    );
    let program = if cfg!(windows) { "python" } else { "python3" };
    let python = "import sys\nif __name__ == \"__main__\":\n    main()\n";
    assert_eq!(
        found("my tool.py", python),
        [(1, format!("{program} my tool.py"))]
    );
    assert_eq!(
        found("run", "#!/usr/bin/env -S bash -e\n"),
        [(0, "bash -e run".into())]
    );
    assert_eq!(found("notes.md", "# if\n"), []);
}

#[test]
fn project_files() {
    let folder = folder(&[
        ("mise.toml", "[tasks.dev]\n"),
        ("package.json", "{\n\"scripts\": {\n\"lint\": \"x\"\n}}"),
        ("docs/Makefile", "html:\n"),
    ]);
    let found = commands(&project_targets(folder.path()));
    assert_eq!(
        found,
        [(0, "mise run dev".into()), (2, "npm run lint".into())]
    );
}
