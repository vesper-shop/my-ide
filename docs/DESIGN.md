# Design

It reads code like JetBrains and looks like Typora: the text is the page, and a feature is a key or a
click. Type follows [Typography](https://cuvii.dev/notes/zh/typography/): space makes the hierarchy
before size, weight or color do.

- **Window:** warm grey, with rounded cards for the page and the output. No lines between them, no
  toolbar, no status bar.
- **Bar:** the sidebar button, the tabs, what runs, and one button to run or stop it. What can run is
  listed under the file that offers it.
- **Sidebar:** quieter than the page. At the top are the project, which switches to another, and search; at
  the bottom the branch, what to pull and push, and the changes. A row is one grey icon and a name; only a
  change has a color, and what Git ignores is dimmed.
- **Code:** 13 px, across the page. A thin mark beside a line shows that it changed.
- **Markdown:** rendered, at 16 px on 28 px lines, in a column of 640 px: 40 Chinese characters. A heading
  is closer to its own text than to the text above. One button in the corner switches to the
  same place in the source.
- **Git:** the history takes the place of the files: first what is not committed, then the commits, each with
  its files under it. The page shows the diff.
- **Dialogs:** one kind of list for files, text, names, projects, branches and what can run.
- **Color:** `themes/ide.json`, light and dark. Warm neutrals, sand for selections; green, amber and red
  for added, modified and deleted. Views use theme colors only.
- **Logo:** `bundle/icon.svg`, a caret between angle brackets, on a light tile that shows on a dark Dock.
  The bundle script renders it.
