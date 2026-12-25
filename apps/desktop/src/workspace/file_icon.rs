use gpui_kit::assets::IconName;

pub fn file_icon(name: &str) -> IconName {
    let name = name.to_lowercase();
    let extension = name.rsplit_once('.').map_or("", |(_, extension)| extension);
    match extension {
        "md" | "mdx" | "txt" | "rst" | "pdf" | "doc" | "docx" => IconName::FileText,
        "json" | "jsonc" | "json5" | "jsonl" | "xml" | "csv" => IconName::Braces,
        "toml" | "yaml" | "yml" | "ini" | "conf" | "cfg" | "env" | "plist" => IconName::Settings2,
        "lock" => IconName::Lock,
        "html" | "htm" => IconName::Globe,
        "css" | "scss" | "less" => IconName::Palette,
        "sql" | "db" | "sqlite" => IconName::Database,
        "sh" | "bash" | "zsh" | "fish" | "ps1" | "bat" => IconName::SquareTerminal,
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" | "ico" | "icns" => IconName::Image,
        "rs" | "ts" | "tsx" | "mts" | "cts" | "js" | "jsx" | "mjs" | "cjs" | "svelte" | "vue"
        | "astro" | "py" | "go" | "c" | "h" | "cc" | "cpp" | "hpp" | "m" | "mm" | "swift"
        | "kt" | "java" | "cs" | "rb" | "php" | "lua" | "zig" | "scala" | "ex" | "exs" | "scm" => {
            IconName::CodeXml
        }
        _ if name.starts_with(".git") => IconName::GitBranch,
        _ => IconName::File,
    }
}
