use gpui_kit::component::input::TabSize;

pub fn of(text: &str) -> TabSize {
    // A single space aligns block comments; it is not indentation.
    let mut indented = text
        .lines()
        .filter(|line| line.starts_with('\t') || line.starts_with("  "))
        .filter(|line| !line.trim().is_empty());
    let (tab_size, hard_tabs) = match indented.next() {
        Some(line) if line.starts_with('\t') => (4, true),
        Some(line) if line.len() - line.trim_start().len() == 2 => (2, false),
        _ => (4, false),
    };
    TabSize {
        tab_size,
        hard_tabs,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn first_indented_line() {
        let of = |text| {
            let indentation = super::of(text);
            (indentation.tab_size, indentation.hard_tabs)
        };
        assert_eq!(of("a:\n  b:\n      c"), (2, false));
        assert_eq!(of("fn a() {\n  \n    b();\n}"), (4, false));
        assert_eq!(of("/**\n * text\n */\nif a {\n\tb()\n}"), (4, true));
        assert_eq!(of(""), (4, false));
    }
}
