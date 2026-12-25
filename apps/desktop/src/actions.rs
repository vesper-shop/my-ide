use gpui_kit::base::actions::{Confirm, SelectDown, SelectUp};
use gpui_kit::component::input::GoToDefinition;
use gpui_kit::*;

actions!(
    ide,
    [
        Open,
        SwitchProject,
        Save,
        Reveal,
        CloseTab,
        NextTab,
        PreviousTab,
        GoToFile,
        GoToLine,
        SearchFolder,
        FindUsages,
        FileStructure,
        Back,
        Forward,
        ToggleSource,
        ToggleSidebar,
        ToggleChanges,
        Commit,
        UndoCommit,
        Discard,
        Fetch,
        Pull,
        Push,
        ShowBranches,
        MergeBranch,
        DeleteBranch,
        Abort,
        Stash,
        RestoreStash,
        ShowHistory,
        ShowFileHistory,
        NextChange,
        PreviousChange,
        ToggleSplit,
        Run,
        RunTarget,
        Stop,
        ToggleOutput,
        CheckForUpdates,
        Quit
    ]
);

pub const REVEAL: &str = if cfg!(target_os = "macos") {
    "Reveal in Finder"
} else if cfg!(windows) {
    "Show in File Explorer"
} else {
    "Show in File Manager"
};

macro_rules! primary {
    ($keys:literal) => {
        if cfg!(target_os = "macos") {
            concat!("cmd-", $keys)
        } else {
            concat!("ctrl-", $keys)
        }
    };
}

pub fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new(primary!("o"), Open, None),
        KeyBinding::new(primary!("alt-o"), SwitchProject, None),
        KeyBinding::new(primary!("s"), Save, None),
        KeyBinding::new(primary!("w"), CloseTab, None),
        KeyBinding::new("ctrl-tab", NextTab, None),
        KeyBinding::new("ctrl-shift-tab", PreviousTab, None),
        // GPUI reports the symbol that Shift types, without Shift.
        KeyBinding::new(primary!("}"), NextTab, None),
        KeyBinding::new(primary!("{"), PreviousTab, None),
        KeyBinding::new(primary!("shift-o"), GoToFile, None),
        KeyBinding::new(primary!("p"), GoToFile, None),
        KeyBinding::new(primary!("l"), GoToLine, None),
        KeyBinding::new(primary!("shift-f"), SearchFolder, None),
        KeyBinding::new(primary!("b"), GoToDefinition, Some("Input")),
        KeyBinding::new("alt-f7", FindUsages, None),
        KeyBinding::new(primary!("f12"), FileStructure, None),
        KeyBinding::new(primary!("["), Back, None),
        KeyBinding::new(primary!("]"), Forward, None),
        // The editor binds these keys to its replace panel, which its find panel also opens, and
        // to the indentation, which Tab changes as well.
        KeyBinding::new(primary!("shift-f"), SearchFolder, Some("Input")),
        KeyBinding::new(primary!("["), Back, Some("Input")),
        KeyBinding::new(primary!("]"), Forward, Some("Input")),
        KeyBinding::new(primary!("/"), ToggleSource, None),
        KeyBinding::new(primary!("1"), ToggleSidebar, None),
        KeyBinding::new(primary!("k"), ToggleChanges, None),
        KeyBinding::new(primary!("enter"), Commit, Some("Changes")),
        KeyBinding::new(primary!("enter"), Commit, Some("Changes > Input")),
        KeyBinding::new(primary!("alt-z"), Discard, None),
        KeyBinding::new(primary!("alt-t"), Fetch, None),
        KeyBinding::new(primary!("t"), Pull, None),
        KeyBinding::new(primary!("shift-k"), Push, None),
        KeyBinding::new("ctrl-~", ShowBranches, None),
        KeyBinding::new(primary!("9"), ShowHistory, None),
        KeyBinding::new(primary!("alt-9"), ShowFileHistory, None),
        KeyBinding::new("up", SelectUp, Some("History > Input")),
        KeyBinding::new("down", SelectDown, Some("History > Input")),
        KeyBinding::new("f7", NextChange, None),
        KeyBinding::new("shift-f7", PreviousChange, None),
        KeyBinding::new(primary!("\\"), ToggleSplit, None),
        KeyBinding::new("ctrl-r", Run, None),
        KeyBinding::new("ctrl-alt-r", RunTarget, None),
        KeyBinding::new(primary!("f2"), Stop, None),
        KeyBinding::new(primary!("4"), ToggleOutput, None),
        KeyBinding::new(primary!("q"), Quit, None),
        // The tree handles this action but leaves the key to the application.
        KeyBinding::new("enter", Confirm { secondary: false }, Some("Tree")),
    ]);
    cx.set_menus([
        Menu::new("IDE").items([
            MenuItem::action("Check for Updates…", CheckForUpdates),
            MenuItem::separator(),
            MenuItem::action("Quit IDE", Quit),
        ]),
        Menu::new("File").items([
            MenuItem::action("Open…", Open),
            MenuItem::action("Switch Project…", SwitchProject),
            MenuItem::action("Save", Save),
            MenuItem::action(REVEAL, Reveal),
            MenuItem::separator(),
            MenuItem::action("Close Tab", CloseTab),
        ]),
        Menu::new("Go").items([
            MenuItem::action("Go to File…", GoToFile),
            MenuItem::action("Go to Line…", GoToLine),
            MenuItem::action("Search in Folder…", SearchFolder),
            MenuItem::separator(),
            MenuItem::action("Go to Declaration", GoToDefinition),
            MenuItem::action("Find Usages", FindUsages),
            MenuItem::action("File Structure", FileStructure),
            MenuItem::separator(),
            MenuItem::action("Back", Back),
            MenuItem::action("Forward", Forward),
            MenuItem::separator(),
            MenuItem::action("Next Change", NextChange),
            MenuItem::action("Previous Change", PreviousChange),
        ]),
        Menu::new("Git").items([
            MenuItem::action("Changes and History", ShowHistory),
            MenuItem::action("File History", ShowFileHistory),
            MenuItem::separator(),
            MenuItem::action("Commit…", ToggleChanges),
            MenuItem::action("Undo Last Commit", UndoCommit),
            MenuItem::action("Discard Changes…", Discard),
            MenuItem::separator(),
            MenuItem::action("Fetch", Fetch),
            MenuItem::action("Pull", Pull),
            MenuItem::action("Push", Push),
            MenuItem::separator(),
            MenuItem::action("Branches…", ShowBranches),
            MenuItem::action("Merge Branch…", MergeBranch),
            MenuItem::action("Delete Branch…", DeleteBranch),
            MenuItem::action("Abort Merge or Rebase…", Abort),
            MenuItem::separator(),
            MenuItem::action("Stash Changes", Stash),
            MenuItem::action("Restore Stash…", RestoreStash),
        ]),
        Menu::new("Run").items([
            MenuItem::action("Run", Run),
            MenuItem::action("Run…", RunTarget),
            MenuItem::action("Stop", Stop),
        ]),
        Menu::new("View").items([
            MenuItem::action("Toggle Sidebar", ToggleSidebar),
            MenuItem::action("Toggle Output", ToggleOutput),
            MenuItem::action("Show Source or Preview", ToggleSource),
            MenuItem::action("Toggle Side-by-Side Diff", ToggleSplit),
            MenuItem::separator(),
            MenuItem::action("Next Tab", NextTab),
            MenuItem::action("Previous Tab", PreviousTab),
        ]),
    ]);
}
