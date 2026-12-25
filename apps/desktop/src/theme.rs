use std::time::Duration;

use git::Kind;
use gpui_kit::component::input::CursorBlink;
use gpui_kit::component::{ActiveTheme, Theme, ThemeRegistry};
use gpui_kit::{App, Hsla};

const THEMES: &str = include_str!("../themes/ide.json");
// Every blink draws the window again, also while nobody types.
const BLINKING: Duration = Duration::from_secs(5);

pub fn init(cx: &mut App) {
    let registry = ThemeRegistry::global_mut(cx);
    if let Err(error) = registry.load_themes_from_str(THEMES) {
        eprintln!("IDE could not read its theme, using the default: {error}");
        return;
    }
    let themes = registry.themes();
    let (Some(light), Some(dark)) = (
        themes.get("IDE Light").cloned(),
        themes.get("IDE Dark").cloned(),
    ) else {
        return;
    };
    let theme = Theme::global_mut(cx);
    theme.light_theme = light;
    theme.dark_theme = dark;
    theme.cursor_blink = CursorBlink::default().with_idle_timeout(BLINKING);
    Theme::sync_system_appearance(None, cx);
}

pub fn change_color(kind: Kind, cx: &App) -> Hsla {
    match kind {
        Kind::Added => cx.theme().success,
        Kind::Modified => cx.theme().warning,
        Kind::Deleted | Kind::Conflicted => cx.theme().danger,
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::component::ThemeSet;

    #[test]
    fn palettes() {
        let set: ThemeSet = serde_json::from_str(super::THEMES).unwrap();
        let names: Vec<_> = set.themes.iter().map(|t| t.name.to_string()).collect();
        assert_eq!(names, ["IDE Light", "IDE Dark"]);
    }
}
