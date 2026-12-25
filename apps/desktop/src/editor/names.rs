use std::ops::Range;
use std::path::{Path, PathBuf};

use gpui_kit::component::input::{DefinitionProvider, Rope, RopeExt as _};
use gpui_kit::*;
use lsp_types::LocationLink;
use symbols::Source;

/// Makes every name a link while ⌘ is down. Where it leads is looked up once it is followed.
pub struct NameLinks(pub PathBuf);

impl DefinitionProvider for NameLinks {
    fn definitions(
        &self,
        text: &Rope,
        offset: usize,
        _: &mut Window,
        cx: &mut App,
    ) -> Task<Result<Vec<LocationLink>>> {
        let (file, text) = (self.0.clone(), text.clone());
        cx.background_spawn(async move {
            let target_uri = "file:///".parse()?;
            let content = text.to_string();
            let source = Source::parse(&file, &content);
            let Some(name) = source.and_then(|source| source.name_at(offset)) else {
                return Ok(Vec::new());
            };
            let [start, end] = [name.start, name.end].map(|at| text.offset_to_position(at));
            let range = lsp_types::Range { start, end };
            Ok(vec![LocationLink {
                origin_selection_range: Some(range),
                target_uri,
                target_range: range,
                target_selection_range: range,
            }])
        })
    }
}

pub fn repeated(file: &Path, text: &Rope, caret: usize) -> Vec<Range<usize>> {
    let content = text.to_string();
    let Some(source) = Source::parse(file, &content) else {
        return Vec::new();
    };
    let uses = source.name_at(caret).map(|name| source.name_uses(&name));
    uses.filter(|uses| uses.len() > 1).unwrap_or_default()
}
