use std::ops::Range;
use std::time::Duration;

use similar::{DiffOp, TextDiff};

use crate::Kind;

// Beyond this the lines are compared less exactly, which only matters for two unrelated texts.
const TIME: Duration = Duration::from_millis(500);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LineChange {
    /// Empty where lines were deleted, before the line they were above.
    pub lines: Range<usize>,
    pub kind: Kind,
}

pub fn line_changes(old: &str, new: &str) -> Vec<LineChange> {
    let diff = TextDiff::configure().timeout(TIME).diff_lines(old, new);
    let changes = diff.ops().iter().filter_map(|op| {
        let kind = match op {
            DiffOp::Equal { .. } => return None,
            DiffOp::Insert { .. } => Kind::Added,
            DiffOp::Replace { .. } => Kind::Modified,
            DiffOp::Delete { .. } => Kind::Deleted,
        };
        let lines = op.new_range();
        Some(LineChange { lines, kind })
    });
    changes.collect()
}
