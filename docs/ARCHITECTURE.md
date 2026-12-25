# Architecture

| Part                       | Owns                                                              |
| -------------------------- | ----------------------------------------------------------------- |
| `crates/project`           | Folder entries, the file list and its matching, text search       |
| `crates/symbols`           | Names in code; a language is a grammar and a query                |
| `crates/runner`            | What a file can run, and running it                               |
| `crates/git`               | Status, commits, branches, remotes and stashes, with `git` itself |
| `apps/desktop`             | The application                                                   |
| `windows`                  | Open windows, which one a path goes to, closing and quitting      |
| `update`                   | Finding, installing and restarting into a newer release           |
| `web`                      | Loading the pictures of Markdown                                  |
| `workspace`                | One window: the start page, then the folders open in it           |
| `workspace/folder`         | Layout, running, going to names, Git                              |
| `workspace/tree`, `tabs`, `output` | The parts of an open folder                               |
| `workspace/git`            | The history, the commit page, and the diff both show              |
| `workspace/finder`, `search`, `places`, `choices` | What the lists in dialogs offer            |
| `workspace/dialog`         | How such a dialog and its rows look                               |
| `editor`                   | One file: reading, saving, marks, names; Markdown and pictures    |

Dependencies point down: `windows` → `workspace` → `folder` → `tabs` → `editor`. Views do not know each
other; they emit events.

## Behavior

- A folder opens in its own window, and a file in the window of its folder or Git repository. Switching
  projects stays in the window. The other project keeps its tabs, its edits and what it runs.
- Activating a window reads its tree and unedited files again. Saving over a change on disk asks first.
- UTF-8 text opens, and the pictures that gpui decodes. Searches skip files over 8 MiB and stop at 500 lines.
- Names are matched by text, without types or an index: a lookup parses the files that contain the
  name. Variables stay within their function.
- Git is read when a window is activated and after saving, for a tab behind only once it is shown. What
  changes a repository goes through the login shell on macOS and Linux, so hooks, signing and credentials
  are the user's own.
- A pull fast-forwards, or asks whether to rebase or merge. Nothing is forced: no `push --force`, and only
  merged branches are deleted.
- Conflicts are resolved in the files. The commit button then continues the merge or rebase.
- An installed app looks for a newer release when it starts, and downloads it only when told to. It asks
  about unsaved files before it installs and restarts.
- Running saves first. A window runs one program at a time and without input, in a terminal under the login
  shell. Windows has neither, so there the program writes to a pipe.
- Only macOS shows menus by itself. Elsewhere a button in the title bar opens the same ones.

## Size and energy

- Most of the binary is the grammars. They are only read when a file needs them.
- Nothing polls or animates. The caret stops blinking after 5 seconds, and output is drawn at most 20
  times a second.
