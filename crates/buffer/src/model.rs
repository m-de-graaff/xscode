//! A text buffer with versions and undo. Follows the editing part of VS Code's
//! `src/vs/editor/common/model/textModel.ts` and `editStack.ts`.

use crate::eol::Eol;
use crate::position::Selection;
use crate::text_buffer::edits::Op;
use crate::text_buffer::{AppliedEdit, Edit, EditError, TextBuffer};
use crate::text_change::TextChange;
use crate::undo::{EolChange, UndoStack, UndoStep};

/// What [`TextModel::push_edits`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PushOutcome {
    pub edits: Vec<AppliedEdit>,
    /// The cursors after the edit, as the caller computed them.
    pub selections: Option<Vec<Selection>>,
}

/// What an undo or a redo did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UndoOutcome {
    pub edits: Vec<AppliedEdit>,
    /// The line ending of every line changed too, so char offsets from before are worthless.
    pub eol_changed: bool,
    /// Where the cursors go, if the edits recorded it.
    pub selections: Option<Vec<Selection>>,
}

/// The text of an open file, its version and its undo history.
#[derive(Debug, Clone)]
pub struct TextModel {
    buffer: TextBuffer,
    undo: UndoStack,
    version: u64,
    alternative_version: u64,
}

impl TextModel {
    pub fn new(buffer: TextBuffer) -> Self {
        Self {
            buffer,
            undo: UndoStack::default(),
            version: 1,
            alternative_version: 1,
        }
    }

    /// The text, to read. Clone it for a snapshot.
    pub fn buffer(&self) -> &TextBuffer {
        &self.buffer
    }

    /// Goes up with every change, undo and redo included.
    pub fn version(&self) -> u64 {
        self.version
    }

    /// Like `version`, but undo and redo bring back the number the text had. The file has unsaved
    /// changes when this differs from its value at the last save.
    pub fn alternative_version(&self) -> u64 {
        self.alternative_version
    }

    /// Applies `edits` as [`TextBuffer::apply_edits`] does and makes them undoable, as one step
    /// with the edits since the last [`push_undo_stop`](Self::push_undo_stop).
    ///
    /// `before` is where the cursors are now: undo puts them back. `after` computes where they
    /// go: redo puts them there.
    pub fn push_edits(
        &mut self,
        before: Option<Vec<Selection>>,
        edits: &[Edit],
        after: impl FnOnce(&[AppliedEdit]) -> Option<Vec<Selection>>,
    ) -> Result<PushOutcome, EditError> {
        let before_version = self.alternative_version;
        let edits = self.buffer.apply_edits(edits)?;
        self.note_edits(&edits);
        let selections = after(&edits);

        let mut changes: Vec<_> = edits.iter().map(|edit| edit.change.clone()).collect();
        changes.sort_by_key(|change| change.old_position);
        self.undo.push(UndoStep {
            changes,
            eol: None,
            before_version,
            after_version: self.alternative_version,
            before_selections: before,
            after_selections: selections.clone(),
            open: true,
        });
        Ok(PushOutcome { edits, selections })
    }

    /// Changes the line ending of every line, undoable as one step with the edits since the last
    /// undo stop. Returns false when every line already used `eol`.
    pub fn push_eol(&mut self, eol: Eol) -> bool {
        let before = self.buffer.clone();
        let before_version = self.alternative_version;
        if !self.change_eol(eol) {
            return false;
        }
        self.undo.push(UndoStep {
            changes: Vec::new(),
            eol: Some(EolChange {
                before: before.eol(),
                after: eol,
                mixed: before.has_mixed_eol().then_some(before),
            }),
            before_version,
            after_version: self.alternative_version,
            before_selections: None,
            after_selections: None,
            // Char offsets of later edits count the new line ending and those of earlier edits the
            // old one, so they cannot be merged. VS Code merges them when no undo stop comes
            // between, and then undoes at the wrong place.
            open: false,
        });
        true
    }

    /// The edits before and after this are undone separately.
    pub fn push_undo_stop(&mut self) {
        self.undo.close_last();
    }

    pub fn can_undo(&self) -> bool {
        self.undo.can_undo()
    }

    pub fn can_redo(&self) -> bool {
        self.undo.can_redo()
    }

    /// Takes back the last step. `None` when there is nothing to undo.
    pub fn undo(&mut self) -> Option<UndoOutcome> {
        let step = self.undo.undo()?;
        let op = |(index, change): (usize, &TextChange)| Op {
            index,
            start: change.new_position,
            end: change.new_end(),
            text: change.old_text.clone(),
        };
        let ops = step.changes.iter().enumerate().map(op).collect();
        let version = step.before_version;
        let eol = step.eol.as_ref().map(|eol| (eol.before, eol.mixed.clone()));
        let selections = step.before_selections.clone();

        // The step's offsets count the line ending from before it, so that comes back first.
        let eol_changed = match eol {
            Some((_, Some(mixed))) => {
                self.buffer = mixed;
                self.note_change();
                true
            }
            Some((eol, None)) => self.change_eol(eol),
            None => false,
        };
        let edits = self.buffer.apply_ops(ops);
        self.note_edits(&edits);
        self.alternative_version = version;
        Some(UndoOutcome {
            edits,
            eol_changed,
            selections,
        })
    }

    /// Does the last undone step again. `None` when there is nothing to redo.
    pub fn redo(&mut self) -> Option<UndoOutcome> {
        let step = self.undo.redo()?;
        let op = |(index, change): (usize, &TextChange)| Op {
            index,
            start: change.old_position,
            end: change.old_end(),
            text: change.new_text.clone(),
        };
        let ops = step.changes.iter().enumerate().map(op).collect();
        let (eol, version) = (step.eol.as_ref().map(|eol| eol.after), step.after_version);
        let selections = step.after_selections.clone();

        let edits = self.buffer.apply_ops(ops);
        self.note_edits(&edits);
        let eol_changed = eol.is_some_and(|eol| self.change_eol(eol));
        self.alternative_version = version;
        Some(UndoOutcome {
            edits,
            eol_changed,
            selections,
        })
    }

    fn change_eol(&mut self, eol: Eol) -> bool {
        let changed = self.buffer.set_eol(eol);
        if changed {
            self.note_change();
        }
        changed
    }

    fn note_edits(&mut self, edits: &[AppliedEdit]) {
        if edits.iter().any(|edit| !edit.is_noop()) {
            self.note_change();
        }
    }

    fn note_change(&mut self) {
        self.version += 1;
        self.alternative_version = self.version;
    }
}
