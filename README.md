<img src="apps/desktop/bundle/icon.svg" width="96" alt="">

# IDE

A small macOS app for reading code, in Rust on [GPUI Kit](https://github.com/longbridge/gpui-kit): follow
names, search, browse Git history and diffs, read Markdown, run what a file offers, and edit a little.

```sh
mise install
mise run dev [folder or files]
mise run bundle --install        # IDE.app in /Applications
```

Keys follow JetBrains, and the menus list them all.

| Keys     | Action                             |
| -------- | ---------------------------------- |
| ⌘P / ⇧⌘F | Go to file / Search text           |
| ⌘B / ⌥F7 | Go to declaration / Find usages    |
| ⌥⌘O      | Switch project                     |
| ⌘9 / ⌥⌘9 | Changes and history / of this file |
| ⌘K       | Commit                             |
| ⌃R       | Run                                |
| ⌘/       | Read or edit Markdown              |

[Architecture](docs/ARCHITECTURE.md) · [Design](docs/DESIGN.md)
