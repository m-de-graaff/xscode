//! Changing the text at every cursor, and where the cursors go. Follows VS Code 1.150.0's
//! `CommandExecutor` in `src/vs/editor/common/cursor/cursor.ts`, `nodeAcceptEdit` in
//! `src/vs/editor/common/model/intervalTree.ts` and `pushEditOperations` in
//! `src/vs/editor/common/model/textModel.ts`.

use buffer::{AppliedEdit, Edit, Eol, Position, Range, Selection, TextBuffer};

use crate::Editor;
use crate::shared::ModelOp;

/// The kind of the last edit. Another kind starts a new undo step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EditKind {
    Other,
    DeletingLeft,
    DeletingRight,
    Typing,
    /// A first space, or a space after a space.
    FirstSpace,
    MoreSpace,
}

impl EditKind {
    /// Whether an undo step ends between an edit of this kind and typing `next`.
    pub(crate) fn stops_before(self, next: EditKind) -> bool {
        match self {
            // A word is undone with the single space before it.
            EditKind::FirstSpace => false,
            EditKind::MoreSpace => !matches!(next, EditKind::FirstSpace | EditKind::MoreSpace),
            _ => self != next,
        }
    }
}

/// Where a cursor goes after its change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum After {
    /// Behind the new text.
    End,
    /// This many columns before the end of the new text.
    Back(usize),
    /// Along with the text around it.
    Keep,
    /// The same, but text inserted at the cursor goes before it.
    KeepBehind,
    /// As `Keep`, but the selection starts no later than it did.
    KeepStart,
}

/// What a command does at one cursor.
#[derive(Debug)]
pub(crate) struct Change {
    pub(crate) edits: Vec<Edit>,
    pub(crate) after: After,
    /// The edits add indentation that nobody asked for. See `trim_auto_whitespace`.
    pub(crate) auto_whitespace: bool,
}

impl Change {
    pub(crate) fn none() -> Self {
        Self {
            edits: Vec::new(),
            after: After::Keep,
            auto_whitespace: false,
        }
    }

    pub(crate) fn replace(range: Range, text: impl Into<String>) -> Self {
        Self {
            edits: vec![Edit::new(range, text)],
            after: After::End,
            auto_whitespace: false,
        }
    }
}

/// Where find's edits put the primary cursor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FindCursor {
    /// Behind the replacement, as `ReplaceCommand`.
    EndOfEdit,
    /// Along with its text, as `ReplaceAllCommand` tracks the selection.
    Tracked,
}

/// An edit, and the cursor it belongs to.
struct Owned {
    cursor: Option<usize>,
    edit: Edit,
}

impl Editor {
    /// Applies one change per cursor, in the order of the cursors. `stops` says whether an undo
    /// step ends before and after it.
    pub(crate) fn execute(&mut self, kind: EditKind, stops: (bool, bool), changes: Vec<Change>) {
        if stops.0 {
            self.undo_stop();
        }
        self.apply_changes(changes);
        if stops.1 {
            self.undo_stop();
        }
        self.last_edit = kind;
    }

    fn apply_changes(&mut self, changes: Vec<Change>) {
        let mut edits = Vec::new();
        for (cursor, change) in changes.iter().enumerate() {
            edits.extend(
                change
                    .edits
                    .iter()
                    .filter(|edit| !is_nothing(edit))
                    .map(|edit| Owned {
                        cursor: Some(cursor),
                        edit: edit.clone(),
                    }),
            );
        }
        let lost = drop_overlapping(&mut edits, changes.len());
        if edits.is_empty() {
            return;
        }

        let before = self.selections();
        self.trim_auto_whitespace(&before, &mut edits);
        // The order in the text, which is the order `apply_edits` reports them in.
        edits.sort_by_key(|owned| (owned.edit.range.end, owned.edit.range.start));
        let plain: Vec<Edit> = edits.iter().map(|owned| owned.edit.clone()).collect();

        // Cloning a buffer is cheap, and the cursors are needed before the model has changed.
        let mut next = self.buffer().clone();
        let Ok(applied) = next.apply_edits(&plain) else {
            return;
        };
        let moved = Moved::new(self.buffer(), &next, &plain, &applied);

        let mut last_edit = vec![None; changes.len()];
        let mut new_whitespace = Vec::new();
        for (owned, applied) in edits.iter().zip(&applied) {
            let Some(cursor) = owned.cursor else { continue };
            last_edit[cursor] = Some(applied.new_range.end);
            if changes[cursor].auto_whitespace && owned.edit.range.is_empty() {
                new_whitespace.push((owned.edit.range.start.line, applied.new_range));
            }
        }
        let after: Vec<Selection> = (0..changes.len())
            .filter(|cursor| !lost[*cursor])
            .map(|cursor| match (changes[cursor].after, last_edit[cursor]) {
                (After::End, Some(end)) => Selection::cursor(end),
                (After::Back(columns), Some(end)) => {
                    let column = end.column.saturating_sub(columns).max(1);
                    Selection::cursor(Position::new(end.line, column))
                }
                (after, _) => moved.keep(before[cursor], after),
            })
            .collect();

        let auto_whitespace = if self.options().trim_auto_whitespace {
            auto_whitespace_lines(self.buffer(), &next, &new_whitespace)
        } else {
            Vec::new()
        };
        self.push(before, &plain, &after);
        self.auto_whitespace = auto_whitespace;
    }

    /// Changes the text from outside, such as a formatter. The cursors stay with their text.
    pub fn edit(&mut self, edits: &[Edit]) {
        let mut plain = edits.to_vec();
        plain.sort_by_key(|edit| (edit.range.end, edit.range.start));
        let mut next = self.buffer().clone();
        let Ok(applied) = next.apply_edits(&plain) else {
            return;
        };
        let moved = Moved::new(self.buffer(), &next, &plain, &applied);
        let before = self.selections();
        let after: Vec<Selection> = before
            .iter()
            .map(|selection| moved.follow(*selection))
            .collect();
        self.push(before, &plain, &after);
        self.last_edit = EditKind::Other;
    }

    fn push(&mut self, before: Vec<Selection>, edits: &[Edit], after: &[Selection]) {
        let old = self.buffer().clone();
        let pushed = self
            .model
            .push_edits(Some(before.clone()), edits, |_| Some(after.to_vec()));
        if let Ok(pushed) = pushed {
            self.record(ModelOp::Edits {
                before: Some(before),
                edits: edits.to_vec(),
                after: Some(after.to_vec()),
            });
            self.auto_whitespace.clear();
            self.set_cursors_after_edit(after);
            self.text_changed(&old, &pushed.edits);
        }
    }

    /// The rows, folds, scopes, syntax and find follow a change of the text.
    fn text_changed(&mut self, old: &TextBuffer, edits: &[AppliedEdit]) {
        self.view.text_changed(self.model.buffer(), edits);
        self.folds_text_changed(old, edits);
        self.sticky_text_changed();
        self.syntax_edited(edits);
        self.find_text_changed(old, edits);
        self.reveal_folded_cursors();
    }

    /// Makes a change a twin made. The cursors stay with their text.
    pub(crate) fn replay(&mut self, op: ModelOp) {
        match op {
            ModelOp::Edits {
                before,
                edits,
                after,
            } => {
                let old = self.buffer().clone();
                let mut next = old.clone();
                let Ok(applied) = next.apply_edits(&edits) else {
                    return;
                };
                let moved = Moved::new(&old, &next, &edits, &applied);
                let mine: Vec<Selection> = self
                    .selections()
                    .iter()
                    .map(|selection| moved.follow(*selection))
                    .collect();
                if let Ok(pushed) = self.model.push_edits(before, &edits, |_| after) {
                    self.auto_whitespace.clear();
                    self.last_edit = EditKind::Other;
                    self.set_cursors_after_edit(&mine);
                    self.text_changed(&old, &pushed.edits);
                }
            }
            ModelOp::Eol(eol) => {
                let old = self.buffer().clone();
                if self.model.push_eol(eol) {
                    self.syntax_reset();
                    self.find_text_changed(&old, &[]);
                }
            }
            ModelOp::UndoStop => self.model.push_undo_stop(),
            ModelOp::Undo => {
                let old = self.buffer().clone();
                let outcome = self.model.undo();
                self.after_undo(&old, outcome, false);
            }
            ModelOp::Redo => {
                let old = self.buffer().clone();
                let outcome = self.model.redo();
                self.after_undo(&old, outcome, false);
            }
        }
    }

    /// Changes the text for find and replace, as an undo step of its own. The primary cursor
    /// goes where `primary` says, the others move with their text.
    pub(crate) fn replace_for_find(&mut self, mut edits: Vec<Edit>, primary: FindCursor) {
        edits.retain(|edit| !is_nothing(edit));
        if edits.is_empty() {
            return;
        }
        edits.sort_by_key(|edit| (edit.range.end, edit.range.start));
        let mut next = self.buffer().clone();
        let Ok(applied) = next.apply_edits(&edits) else {
            return;
        };
        let moved = Moved::new(self.buffer(), &next, &edits, &applied);
        let before = self.selections();
        let after: Vec<Selection> = before
            .iter()
            .enumerate()
            .map(|(index, selection)| match (index, primary) {
                (0, FindCursor::EndOfEdit) => Selection::cursor(applied[0].new_range.end),
                (0, FindCursor::Tracked) => {
                    let range = selection.range();
                    let (start_stays, end_stays) = if !range.is_empty() {
                        (false, true)
                    } else if range.start.column == self.buffer().line_max_column(range.start.line)
                    {
                        (true, true)
                    } else {
                        (false, false)
                    };
                    directed(moved.range(range, start_stays, end_stays), *selection)
                }
                _ => moved.keep(*selection, After::Keep),
            })
            .collect();
        self.undo_stop();
        self.find_quiet = true;
        self.push(before, &edits, &after);
        self.find_quiet = false;
        self.undo_stop();
        self.last_edit = EditKind::Other;
    }

    /// Changes the line ending of every line, as a part of the current undo step.
    pub fn set_eol(&mut self, eol: Eol) {
        let old = self.buffer().clone();
        if self.model.push_eol(eol) {
            self.record(ModelOp::Eol(eol));
            self.syntax_reset();
            self.find_text_changed(&old, &[]);
        }
    }

    /// `undo`
    pub fn undo(&mut self) {
        let old = self.buffer().clone();
        let outcome = self.model.undo();
        if outcome.is_some() {
            self.record(ModelOp::Undo);
        }
        self.after_undo(&old, outcome, true);
    }

    /// `redo`
    pub fn redo(&mut self) {
        let old = self.buffer().clone();
        let outcome = self.model.redo();
        if outcome.is_some() {
            self.record(ModelOp::Redo);
        }
        self.after_undo(&old, outcome, true);
    }

    /// `own`: this editor undid, and its cursors go where the step says. A twin's cursors stay
    /// with their text, as VS Code gives the undone selections only to the editor with the focus.
    fn after_undo(&mut self, old: &TextBuffer, outcome: Option<buffer::UndoOutcome>, own: bool) {
        let Some(outcome) = outcome else { return };
        self.auto_whitespace.clear();
        self.last_edit = EditKind::Other;
        let selections = match outcome.selections.clone() {
            Some(selections) if own => selections,
            // Only a change of the line endings has no cursors.
            _ if own || outcome.eol_changed => self.selections(),
            _ => self.followed(old, &outcome.edits),
        };
        let selections: Vec<Selection> = selections
            .iter()
            .map(|selection| {
                let buffer = self.model.buffer();
                Selection::new(
                    buffer.clamp_position(selection.anchor),
                    buffer.clamp_position(selection.head),
                )
            })
            .collect();
        self.set_cursors_after_edit(&selections);
        if outcome.eol_changed {
            // The step's edits may count other line endings than the text has now.
            self.view.rebuild(self.model.buffer());
            self.folds_reset();
            self.sticky_text_changed();
            self.syntax_reset();
        } else {
            self.view.text_changed(self.model.buffer(), &outcome.edits);
            self.folds_text_changed(old, &outcome.edits);
            self.sticky_text_changed();
            self.syntax_edited(&outcome.edits);
            self.find_text_changed(old, &outcome.edits);
        }
        self.reveal_folded_cursors();
    }

    /// The cursors moved with the text of edits that were made.
    fn followed(&self, old: &TextBuffer, applied: &[AppliedEdit]) -> Vec<Selection> {
        let mut pairs: Vec<(Edit, AppliedEdit)> = applied
            .iter()
            .map(|edit| {
                let plain = Edit::new(edit.old_range, edit.change.new_text.as_str());
                (plain, edit.clone())
            })
            .collect();
        pairs.sort_by_key(|(edit, _)| (edit.range.end, edit.range.start));
        let (edits, applied): (Vec<Edit>, Vec<AppliedEdit>) = pairs.into_iter().unzip();
        let moved = Moved::new(old, self.buffer(), &edits, &applied);
        self.selections()
            .iter()
            .map(|selection| moved.follow(*selection))
            .collect()
    }

    /// Removes indentation that Enter or Tab added, where nothing was typed after it and all
    /// cursors are now busy elsewhere.
    fn trim_auto_whitespace(&self, before: &[Selection], edits: &mut Vec<Owned>) {
        let near = |selection: &Selection| {
            let range = selection.range();
            edits.iter().any(|Owned { edit, .. }| {
                edit.range.start.line <= range.end.line && edit.range.end.line >= range.start.line
            })
        };
        if self.auto_whitespace.is_empty() || !before.iter().all(near) {
            return;
        }
        let mut trims = Vec::new();
        for line in &self.auto_whitespace {
            let end = self.buffer().line_max_column(*line);
            let used = edits.iter().any(|Owned { edit, .. }| {
                let (range, text) = (edit.range, edit.text.as_str());
                let breaks_at_end = range.start == Position::new(*line, end)
                    && range.is_empty()
                    && text.starts_with('\n');
                let breaks_at_start = range.start == Position::new(*line, 1)
                    && range.is_empty()
                    && text.ends_with('\n');
                (range.start.line..=range.end.line).contains(line)
                    && !breaks_at_end
                    && !breaks_at_start
            });
            if !used {
                trims.push(Owned {
                    cursor: None,
                    edit: Edit::new(Range::new(*line, 1, *line, end), ""),
                });
            }
        }
        edits.extend(trims);
    }
}

fn is_nothing(edit: &Edit) -> bool {
    edit.range.is_empty() && edit.text.is_empty()
}

/// Of two cursors whose edits overlap, the later one is dropped with all its edits. Returns which
/// cursors those are.
fn drop_overlapping(edits: &mut Vec<Owned>, cursors: usize) -> Vec<bool> {
    let mut lost = vec![false; cursors];
    edits.sort_by_key(|owned| std::cmp::Reverse(owned.edit.range.end));
    let mut kept: Vec<(usize, Range)> = Vec::new();
    for Owned { cursor, edit } in edits.iter() {
        let Some(cursor) = *cursor else { continue };
        while let Some((other, range)) = kept.last() {
            if lost[*other] {
                kept.pop();
            } else if *other != cursor && range.start < edit.range.end {
                lost[cursor.max(*other)] = true;
                if lost[cursor] {
                    break;
                }
            } else {
                break;
            }
        }
        if !lost[cursor] {
            kept.push((cursor, edit.range));
        }
    }
    edits.retain(|owned| owned.cursor.is_none_or(|cursor| !lost[cursor]));
    lost
}

/// The lines that got only whitespace from an insert with automatic whitespace. Each insert is
/// the line it was made in and the range of the new text.
fn auto_whitespace_lines(
    old: &TextBuffer,
    new: &TextBuffer,
    inserts: &[(usize, Range)],
) -> Vec<usize> {
    let mut lines = Vec::new();
    for (old_line, range) in inserts {
        let first = old.line(*old_line);
        for line in range.start.line..=range.end.line {
            let old_text = if line == range.start.line {
                &*first
            } else {
                ""
            };
            let blank =
                |buffer: &TextBuffer, line| buffer.first_non_whitespace_column(line).is_none();
            let was_blank = line != range.start.line || blank(old, *old_line);
            if was_blank && blank(new, line) && new.line(line) != old_text {
                lines.push(line);
            }
        }
    }
    lines.dedup();
    lines
}

/// One edit in char offsets.
struct Shift {
    start: usize,
    deleted: usize,
    inserted: usize,
    /// How far the edits before this one moved it.
    before: isize,
}

/// Where places in the old text are in the new text.
struct Moved<'a> {
    old: &'a TextBuffer,
    new: &'a TextBuffer,
    shifts: Vec<Shift>,
}

impl<'a> Moved<'a> {
    fn new(
        old: &'a TextBuffer,
        new: &'a TextBuffer,
        edits: &[Edit],
        applied: &[buffer::AppliedEdit],
    ) -> Self {
        let mut before = 0;
        let shifts = edits
            .iter()
            .zip(applied)
            .map(|(edit, applied)| {
                let range = old.clamp_range(edit.range);
                let start = old.offset_at(range.start);
                let shift = Shift {
                    start,
                    deleted: old.offset_at(range.end) - start,
                    inserted: applied.change.new_text.chars().count(),
                    before,
                };
                before += shift.inserted as isize - shift.deleted as isize;
                shift
            })
            .collect();
        Self { old, new, shifts }
    }

    /// With `stay`, text inserted at the place goes behind it.
    fn offset(&self, position: Position, stay: bool) -> usize {
        let old = self.old.offset_at(position);
        let first = self
            .shifts
            .partition_point(|shift| shift.start + shift.deleted < old);
        let passed = first.checked_sub(1).map_or(0, |last| {
            let shift = &self.shifts[last];
            shift.before + shift.inserted as isize - shift.deleted as isize
        });
        let mut at = old.saturating_add_signed(passed);
        for shift in &self.shifts[first..] {
            if shift.start > old {
                break;
            }
            at = shift.accept(at, stay);
        }
        at
    }

    /// A selection that is kept while its own cursor changes text.
    fn keep(&self, selection: Selection, after: After) -> Selection {
        let range = selection.range();
        let (start_stays, end_stays) = if after == After::KeepBehind {
            (false, false)
        } else if range.is_empty() {
            let at_end = range.start.column == self.old.line_max_column(range.start.line);
            (at_end, at_end)
        } else {
            (false, true)
        };
        let mut kept = self.range(range, start_stays, end_stays);
        if after == After::KeepStart {
            kept.start.column = kept.start.column.min(range.start.column);
        }
        directed(kept, selection)
    }

    /// A selection when the text changes from outside: text added at its edges becomes part of it.
    fn follow(&self, selection: Selection) -> Selection {
        let range = selection.range();
        let followed = self.range(range, true, false);
        if range.is_empty() {
            return Selection::cursor(followed.end);
        }
        directed(followed, selection)
    }

    fn range(&self, range: Range, start_stays: bool, end_stays: bool) -> Range {
        let start = self.offset(range.start, start_stays);
        let end = self.offset(range.end, end_stays).max(start);
        Range::between(self.new.position_at(start), self.new.position_at(end))
    }
}

impl Shift {
    /// Moves an offset that lies at or behind the start of this edit.
    fn accept(&self, at: usize, stay: bool) -> usize {
        let start = self.start.saturating_add_signed(self.before);
        if at < start || (at == start && (self.deleted > 0 || stay)) {
            return at;
        }
        let common = self.deleted.min(self.inserted);
        let in_common =
            at < start + common || (at == start + common && (self.deleted > self.inserted || stay));
        if common > 0 && in_common {
            return at;
        }
        let end = start + self.deleted;
        if at < end || (at == end && stay) {
            return start + self.inserted;
        }
        at - self.deleted + self.inserted
    }
}

/// `range` as a selection in the direction of `like`.
fn directed(range: Range, like: Selection) -> Selection {
    if like.anchor <= like.head {
        Selection::new(range.start, range.end)
    } else {
        Selection::new(range.end, range.start)
    }
}
