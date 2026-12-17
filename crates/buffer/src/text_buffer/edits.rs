//! Applying edits. Follows `applyEdits` in VS Code's
//! `src/vs/editor/common/model/pieceTreeTextBuffer/pieceTreeTextBuffer.ts`.

use super::TextBuffer;
use crate::eol::{self, Eol};
use crate::flags;
use crate::position::Range;
use crate::text_change::{TextChange, shift};

/// Replace the text in `range` with `text`. Both can be empty.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edit {
    pub range: Range,
    pub text: String,
}

impl Edit {
    pub fn new(range: Range, text: impl Into<String>) -> Self {
        Self {
            range,
            text: text.into(),
        }
    }
}

/// What one [`Edit`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppliedEdit {
    /// The replaced range, in the text before all edits.
    pub old_range: Range,
    /// Where the new text is, in the text after all edits.
    pub new_range: Range,
    /// The old and the new text, with their char offsets.
    pub change: TextChange,
}

impl AppliedEdit {
    /// The edit that puts the old text back. Apply the inverses of all edits together.
    pub fn inverse(&self) -> Edit {
        Edit::new(self.new_range, self.change.old_text.as_str())
    }

    /// Nothing was removed and nothing was inserted.
    pub fn is_noop(&self) -> bool {
        self.change.old_text.is_empty() && self.change.new_text.is_empty()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum EditError {
    /// Two edits replace the same text. Nothing was changed.
    #[error("edits overlap")]
    Overlapping,
}

/// An edit as char offsets, with its text in the buffer's line ending.
pub(crate) struct Op {
    /// Place in the list the caller gave.
    pub(crate) index: usize,
    pub(crate) start: usize,
    pub(crate) end: usize,
    pub(crate) text: String,
}

impl TextBuffer {
    /// Applies all edits at once. Every range is in the text as it is now and is clamped to it.
    /// Edits may touch but not overlap; inserts at the same place keep their order. Line breaks
    /// in the new text become the buffer's line ending.
    ///
    /// Returns what each edit did, in the order given. When edits touch, it is in text order
    /// instead, because then the order of the inverse edits matters.
    pub fn apply_edits(&mut self, edits: &[Edit]) -> Result<Vec<AppliedEdit>, EditError> {
        let mut ops: Vec<Op> = edits
            .iter()
            .enumerate()
            .map(|(index, edit)| self.op(index, edit))
            .collect();
        ops.sort_by_key(|op| (op.end, op.start, op.index));
        if ops.windows(2).any(|pair| pair[1].start < pair[0].end) {
            return Err(EditError::Overlapping);
        }
        self.keep_line_breaks_apart(&mut ops);
        Ok(self.apply_ops(ops))
    }

    fn op(&self, index: usize, edit: &Edit) -> Op {
        let range = self.clamp_range(edit.range);
        let mut text = edit.text.as_str();
        // Some language servers send text that ends in half a line break. When the rest of the
        // line break is already in the buffer, keeping the \r would add an empty line.
        if self.eol == Eol::CrLf
            && range.end.line < self.line_count()
            && range.end.column == self.line_max_column(range.end.line)
        {
            text = text.strip_suffix('\r').unwrap_or(text);
        }
        Op {
            index,
            start: self.offset_at(range.start),
            end: self.offset_at(range.end),
            text: eol::normalize(text, self.eol).into_owned(),
        }
    }

    /// Text with mixed line endings can have a lone \r. A \n that comes to stand behind it would
    /// make one line break of two, so a \r goes in between.
    fn keep_line_breaks_apart(&self, ops: &mut [Op]) {
        // The char in front of the op, in the new text.
        let mut before = None;
        let mut end = 0;
        for index in 0..ops.len() {
            let next_start = ops.get(index + 1).map(|next| next.start);
            let op = &mut ops[index];
            if op.start > end {
                before = Some(self.rope.char(op.start - 1));
            }
            end = op.end;
            let mut after = op.text.chars().next();
            if after.is_none() && next_start != Some(end) {
                after = self.rope.get_char(end);
            }
            if before == Some('\r') && after == Some('\n') {
                op.text.insert(0, '\r');
            }
            before = op.text.chars().next_back().or(before);
        }
    }

    /// Applies ops that are in text order and do not overlap.
    pub(crate) fn apply_ops(&mut self, ops: Vec<Op>) -> Vec<AppliedEdit> {
        let touching = ops.windows(2).any(|pair| pair[1].start == pair[0].end);

        // First everything that needs the old text.
        let mut applied = Vec::with_capacity(ops.len());
        let mut delta = 0;
        for op in ops {
            self.update_flags(&op.text);
            let change = TextChange {
                old_position: op.start,
                old_text: self.rope.slice(op.start..op.end).to_string(),
                new_position: shift(op.start, delta),
                new_text: op.text,
            };
            delta += change.delta();
            let old_range = Range::between(self.position_at(op.start), self.position_at(op.end));
            let edit = AppliedEdit {
                old_range,
                new_range: old_range,
                change,
            };
            applied.push((op.index, edit));
        }

        // The last one first, so that the offsets of the others stay right.
        for (_, edit) in applied.iter().rev() {
            let change = &edit.change;
            self.replace(change.old_position, change.old_end(), &change.new_text);
        }

        for (_, edit) in &mut applied {
            edit.new_range = Range::between(
                self.position_at(edit.change.new_position),
                self.position_at(edit.change.new_end()),
            );
        }
        if !touching {
            applied.sort_by_key(|(index, _)| *index);
        }
        applied.into_iter().map(|(_, edit)| edit).collect()
    }

    pub(super) fn replace(&mut self, start: usize, end: usize, text: &str) {
        if start < end {
            self.rope.remove(start..end);
        }
        if !text.is_empty() {
            self.rope.insert(start, text);
        }
    }

    fn update_flags(&mut self, inserted: &str) {
        if flags::has_non_basic_ascii(inserted) {
            self.might_contain_non_basic_ascii = true;
            self.might_contain_rtl = self.might_contain_rtl || flags::has_rtl(inserted);
        }
    }
}
