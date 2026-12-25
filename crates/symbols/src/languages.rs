use std::sync::LazyLock;

use tree_sitter::{Language, Query};

/// A grammar, and a query for the names its code declares:
/// - `declaration`: known in the whole folder.
/// - `variable`: known in the `scope` around it, or in the whole folder without one, and only after
///   the `binding` around it.
/// - `member`: belongs to a value, so it is never a variable.
pub struct Grammar {
    pub language: Language,
    pub names: Query,
}

impl Grammar {
    fn new(language: impl Into<Language>, names: &str) -> Self {
        let language = language.into();
        let names = Query::new(&language, names).expect("the queries are part of the app");
        Self { language, names }
    }
}

pub fn of(extension: &str) -> Option<&'static Grammar> {
    static C: LazyLock<Grammar> =
        LazyLock::new(|| Grammar::new(tree_sitter_c::LANGUAGE, include_str!("languages/c.scm")));
    static GO: LazyLock<Grammar> =
        LazyLock::new(|| Grammar::new(tree_sitter_go::LANGUAGE, include_str!("languages/go.scm")));
    static PYTHON: LazyLock<Grammar> = LazyLock::new(|| {
        Grammar::new(
            tree_sitter_python::LANGUAGE,
            include_str!("languages/python.scm"),
        )
    });
    static RUST: LazyLock<Grammar> = LazyLock::new(|| {
        Grammar::new(
            tree_sitter_rust::LANGUAGE,
            include_str!("languages/rust.scm"),
        )
    });
    static TYPESCRIPT: LazyLock<Grammar> = LazyLock::new(|| {
        Grammar::new(
            tree_sitter_typescript::LANGUAGE_TYPESCRIPT,
            include_str!("languages/typescript.scm"),
        )
    });
    static TSX: LazyLock<Grammar> = LazyLock::new(|| {
        Grammar::new(
            tree_sitter_typescript::LANGUAGE_TSX,
            include_str!("languages/typescript.scm"),
        )
    });
    match extension {
        "c" | "h" => Some(&C),
        "go" => Some(&GO),
        "py" => Some(&PYTHON),
        "rs" => Some(&RUST),
        "ts" | "mts" | "cts" | "svelte" => Some(&TYPESCRIPT),
        "tsx" | "js" | "jsx" | "mjs" | "cjs" => Some(&TSX),
        _ => None,
    }
}
