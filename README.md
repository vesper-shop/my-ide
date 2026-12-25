<img src="apps/desktop/bundle/icon.svg" width="96" alt="">

# IDE

A small app for reading code, in Rust on [GPUI Kit](https://github.com/longbridge/gpui-kit): follow
names, search, browse Git history and diffs, read Markdown, view pictures, run what a file offers, and edit a little.

```sh
mise install
mise run dev [folder or files]
mise run bundle --install        # IDE.app in /Applications, on macOS
```

[Releases](https://github.com/vesper-shop/my-ide/releases) have the app for macOS, Windows and Linux, and
installed copies update from there, except the `.deb`. The packages have no paid certificate, so the first
launch needs **System Settings → Privacy & Security → Open Anyway** on macOS and **More info → Run anyway**
on Windows.

Keys follow JetBrains, and the menus list them all. On Windows and Linux, ⌘ is Ctrl. Right-click a file to
show it in its folder, open it with its default app or copy its path.

| Keys     | Action                             |
| -------- | ---------------------------------- |
| ⌘P / ⇧⌘F | Go to file / Search text           |
| ⌘B / ⌥F7 | Go to declaration / Find usages    |
| ⌥⌘O      | Switch project                     |
| ⌘9 / ⌥⌘9 | Changes and history / of this file |
| ⌘K       | Commit                             |
| ⌃R       | Run                                |
| ⌘/       | Source or preview (Markdown, SVG)  |

[Architecture](docs/ARCHITECTURE.md) · [Design](docs/DESIGN.md)
