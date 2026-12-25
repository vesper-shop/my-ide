use std::collections::HashMap;

use gpui_kit::component::text::RenderedText;

/// The name GitHub gives a heading in links.
pub fn name(heading: &str) -> String {
    let kept = |c: &char| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_');
    let name: String = heading.trim().chars().filter(kept).collect();
    name.to_lowercase().replace(' ', "-")
}

pub fn position(text: &RenderedText, wanted: &str) -> Option<usize> {
    let mut repeats = HashMap::<String, usize>::new();
    let mut end = 0;
    text.source().split_inclusive('\n').find_map(|line| {
        let start = end;
        end += line.len();
        let source = line.starts_with('#').then_some(start..end)?;
        let shown = text.range_for_source(source)?;
        let mut name = name(&text.as_str()[shown.clone()]);
        let repeat = repeats.entry(name.clone()).or_default();
        if *repeat > 0 {
            name = format!("{name}-{repeat}");
        }
        *repeat += 1;
        (name == wanted).then_some(shown.start)
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn names() {
        assert_eq!(super::name("What's new, in 1.2?"), "whats-new-in-12");
        assert_eq!(
            super::name("snake_case - 中文 标题"),
            "snake_case---中文-标题"
        );
    }
}
