use std::borrow::Cow;

use gpui_kit::assets::{Assets, icon_assets};
use gpui_kit::{AssetSource, Result, SharedString};

pub const LOGO: &str = "logo.svg";

icon_assets!(
    WindowIcons,
    [
        ArrowDown,
        ArrowUp,
        Braces,
        Check,
        ChevronDown,
        ChevronRight,
        CodeXml,
        Database,
        Eye,
        File,
        FileDiff,
        FileText,
        Folder,
        FolderOpen,
        GitBranch,
        Globe,
        Image,
        Lock,
        Palette,
        PanelLeft,
        Pencil,
        Play,
        Search,
        Settings2,
        Square,
        SquareTerminal,
        X
    ]
);

pub struct AppAssets;

impl AssetSource for AppAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if path == LOGO {
            return Ok(Some(include_bytes!("../bundle/icon.svg").into()));
        }
        match WindowIcons.load(path)? {
            Some(bytes) => Ok(Some(bytes)),
            None => Assets.load(path),
        }
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut paths = Assets.list(path)?;
        paths.extend(WindowIcons.list(path)?);
        paths.sort();
        paths.dedup();
        Ok(paths)
    }
}
