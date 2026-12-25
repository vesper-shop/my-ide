/// The highlighter's name for the language of a file. It knows most extensions by themselves.
pub fn of(file_name: &str) -> String {
    let name = file_name.to_lowercase();
    let extension = match name.rsplit_once('.') {
        Some((_, extension)) => extension,
        None => "text",
    };
    let language = match (name.as_str(), extension) {
        ("makefile" | "gnumakefile", _) | (_, "mk") => "make",
        ("cmakelists.txt", _) => "cmake",
        ("cargo.lock" | "uv.lock" | "poetry.lock", _) => "toml",
        (_, "zsh" | "zshrc" | "zprofile" | "zshenv" | "bashrc" | "bash_profile") => "bash",
        (_, "jsx" | "mjs" | "cjs") => "javascript",
        (_, "mts" | "cts") => "typescript",
        (_, "h" | "m") => "c",
        (_, "cc" | "cxx" | "hh" | "hpp" | "hxx" | "mm") => "cpp",
        (_, "htm" | "xml" | "svg" | "plist" | "vue") => "html",
        (_, "less") => "css",
        (_, "patch") => "diff",
        (_, "gql") => "graphql",
        (_, "exs") => "elixir",
        _ => extension,
    };
    language.into()
}

#[cfg(test)]
mod tests {
    #[test]
    fn file_names() {
        assert_eq!(super::of("main.rs"), "rs");
        assert_eq!(super::of("App.JSX"), "javascript");
        assert_eq!(super::of("Makefile"), "make");
        assert_eq!(super::of("Cargo.lock"), "toml");
        assert_eq!(super::of(".zshrc"), "bash");
        assert_eq!(super::of("LICENSE"), "text");
    }
}
