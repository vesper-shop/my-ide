use std::ops::Range;
use std::path::Path;

use tree_sitter::{Parser, Point, Query, QueryCursor, StreamingIterator, Tree};

use crate::languages;

/// The names in a file of code. All ranges are bytes of its text.
pub struct Source<'a> {
    text: &'a str,
    tree: Tree,
    declarations: Vec<Range<usize>>,
    variables: Vec<Variable>,
    members: Vec<Range<usize>>,
}

struct Variable {
    name: Range<usize>,
    scope: Range<usize>,
    /// In `let a = a + 1` the second `a` is still the one from before.
    known_from: usize,
}

impl<'a> Source<'a> {
    pub fn parse(file: &Path, text: &'a str) -> Option<Self> {
        let extension = file.extension()?.to_str()?;
        let grammar = languages::of(extension)?;
        let mut parser = Parser::new();
        parser.set_language(&grammar.language).ok()?;
        if extension == "svelte" {
            parser.set_included_ranges(&scripts(text)).ok()?;
        }
        let mut source = Self {
            text,
            tree: parser.parse(text, None)?,
            declarations: Vec::new(),
            variables: Vec::new(),
            members: Vec::new(),
        };
        source.collect_names(&grammar.names);
        Some(source)
    }

    pub fn text(&self, range: &Range<usize>) -> &'a str {
        &self.text[range.clone()]
    }

    pub fn name_at(&self, offset: usize) -> Option<Range<usize>> {
        let (before, after) = self.text.split_at_checked(offset)?;
        let start = before.trim_end_matches(is_name_char).len();
        let end = self.text.len() - after.trim_start_matches(is_name_char).len();
        Some(start..end).filter(|range| self.is_name(range))
    }

    /// The names that the whole folder knows.
    pub fn declarations(&self) -> &[Range<usize>] {
        &self.declarations
    }

    /// The declaration of the variable that the name at `range` stands for.
    pub fn variable(&self, range: &Range<usize>) -> Option<Range<usize>> {
        self.find_variable(range)
            .map(|variable| variable.name.clone())
    }

    /// Where the file uses `name`, apart from variables that have it.
    pub fn uses(&self, name: &str) -> Vec<Range<usize>> {
        let mut uses = self.names(name);
        uses.retain(|range| self.find_variable(range).is_none());
        uses
    }

    /// Where the file uses what the name at `range` stands for.
    pub fn name_uses(&self, range: &Range<usize>) -> Vec<Range<usize>> {
        let name = self.text(range);
        let Some(variable) = self.find_variable(range) else {
            return self.uses(name);
        };
        let mut uses = self.names(name);
        uses.retain(|range| {
            let other = self.find_variable(range);
            other.is_some_and(|other| other.scope == variable.scope)
        });
        uses
    }

    fn find_variable(&self, range: &Range<usize>) -> Option<&Variable> {
        if self.members.contains(range) || self.declarations.contains(range) {
            return None;
        }
        let name = self.text(range);
        let known = self.variables.iter().filter(|variable| {
            let is_known = variable.known_from <= range.start && range.end <= variable.scope.end;
            (variable.name == *range || is_known) && self.text(&variable.name) == name
        });
        known.max_by_key(|variable| variable.name.start)
    }

    fn names(&self, name: &str) -> Vec<Range<usize>> {
        let found = self.text.match_indices(name);
        let found = found.map(|(start, _)| start..start + name.len());
        found.filter(|range| self.is_name(range)).collect()
    }

    /// Names in comments and strings are only text.
    fn is_name(&self, range: &Range<usize>) -> bool {
        let is_whole = !self.text[..range.start].ends_with(is_name_char)
            && !self.text[range.end..].starts_with(is_name_char);
        if range.is_empty() || !is_whole {
            return false;
        }
        let mut parsed = self.tree.included_ranges().into_iter();
        if !parsed.any(|part| part.start_byte <= range.start && range.end <= part.end_byte) {
            return true;
        }
        let root = self.tree.root_node();
        let node = root.descendant_for_byte_range(range.start, range.end);
        node.is_some_and(|node| node.byte_range() == *range && node.kind().contains("identifier"))
    }

    fn collect_names(&mut self, query: &Query) {
        let mut cursor = QueryCursor::new();
        let mut captures = cursor.captures(query, self.tree.root_node(), self.text.as_bytes());
        // Captures come in the order of the text, so these come before the names in them.
        let mut around: Vec<(Around, Range<usize>)> = Vec::new();
        while let Some((found, index)) = captures.next() {
            let capture = found.captures()[*index];
            let range = capture.node.byte_range();
            match query.capture_names()[capture.index as usize] {
                "scope" => around.push((Around::Scope, range)),
                "binding" => around.push((Around::Binding, range)),
                "declaration" => self.declarations.push(range),
                "member" => self.members.push(range),
                _ => {
                    around.retain(|(_, part)| part.end > range.start);
                    let scope = around.iter().rfind(|(kind, _)| *kind == Around::Scope);
                    let Some((_, scope)) = scope else {
                        self.declarations.push(range);
                        continue;
                    };
                    let known_from = match around.last() {
                        Some((Around::Binding, binding)) => binding.end,
                        _ => range.start,
                    };
                    self.variables.push(Variable {
                        name: range,
                        scope: scope.clone(),
                        known_from,
                    });
                }
            }
        }
    }
}

#[derive(PartialEq)]
enum Around {
    Scope,
    Binding,
}

fn is_name_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '$'
}

fn scripts(text: &str) -> Vec<tree_sitter::Range> {
    let mut ranges = Vec::new();
    let mut offset = 0;
    while let Some(tag) = text[offset..].find("<script").map(|at| offset + at)
        && let Some(start) = text[tag..].find('>').map(|at| tag + at + 1)
        && let Some(end) = text[start..].find("</script>").map(|at| start + at)
    {
        ranges.push(tree_sitter::Range {
            start_byte: start,
            end_byte: end,
            start_point: point(text, start),
            end_point: point(text, end),
        });
        offset = end;
    }
    ranges
}

fn point(text: &str, offset: usize) -> Point {
    let before = &text[..offset];
    let row = before.matches('\n').count();
    Point::new(row, offset - before.rfind('\n').map_or(0, |at| at + 1))
}
