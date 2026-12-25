# Repository Guidelines

Read [Architecture](docs/ARCHITECTURE.md) and [Design](docs/DESIGN.md) first.

- This is for reading code, with basic editing, running and Git. Language servers, plugins, interactive
  terminals and settings are out of scope.
- Keep it small, in features and in elements on screen. A new feature gets a key and a menu item; only what
  is used all the time also gets a button.
- Use what GPUI Kit has before building a view. `crates/` stays free of GPUI.
- No `utils`/`helpers` modules, one-line wrappers or fallbacks that hide an error.
- Comments say why, not what. Names are nouns or short phrases, tests included.
- Dependencies are declared once in the root `Cargo.toml`.
- One task is one Conventional Commit on `main`.

Before finishing: `mise run check`, `mise run e2e`, a light and a dark screenshot of visible changes,
and the owning doc updated. The e2e tests open real windows, so they need a desktop session and cover
only the main paths; the rest is tested in `crates/*/tests/` and `workspace/tests/`.

The `driver` feature takes commands on stdin, which is how to take a screenshot:

```sh
GPUI_KIT_DRIVER=stdin cargo run -p my-ide --features driver -- README.md <<'EOF'
appearance dark
key secondary-shift-o
screenshot /tmp/ide.png
quit
EOF
```

To release, raise `version` in `apps/desktop/Cargo.toml`, run the `Release` workflow and publish its
draft. The secret `TAURI_SIGNING_PRIVATE_KEY` signs updates for the public key in `update.rs`; installed
copies accept no other key, so never replace the pair.
