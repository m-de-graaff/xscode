//! The undo and redo stacks. Follows `SingleModelEditStackElement` in VS Code's
//! `src/vs/editor/common/model/editStack.ts`.

use crate::compress::compress;
use crate::eol::Eol;
use crate::position::Selection;
use crate::text_buffer::TextBuffer;
use crate::text_change::TextChange;

/// A change of the line ending of every line.
#[derive(Debug, Clone)]
pub(crate) struct EolChange {
    pub(crate) before: Eol,
    pub(crate) after: Eol,
    /// The text before it, if its line endings were mixed: they cannot be worked out again.
    pub(crate) mixed: Option<TextBuffer>,
}

/// Everything one undo takes back: one or more edits, and possibly a change of line ending.
#[derive(Debug, Clone)]
pub(crate) struct UndoStep {
    /// The edits merged into one, in text order. They come before `eol`.
    pub(crate) changes: Vec<TextChange>,
    pub(crate) eol: Option<EolChange>,
    pub(crate) before_version: u64,
    pub(crate) after_version: u64,
    pub(crate) before_selections: Option<Vec<Selection>>,
    pub(crate) after_selections: Option<Vec<Selection>>,
    /// The next edit joins this step.
    pub(crate) open: bool,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct UndoStack {
    past: Vec<UndoStep>,
    future: Vec<UndoStep>,
}

impl UndoStack {
    /// Adds a step for something that just happened, or joins it to the last step if that one is
    /// still open. Either way there is nothing left to redo.
    pub(crate) fn push(&mut self, step: UndoStep) {
        self.future.clear();
        match self.past.last_mut() {
            Some(last) if last.open => {
                last.changes = compress(std::mem::take(&mut last.changes), step.changes);
                last.eol = step.eol;
                last.after_version = step.after_version;
                last.after_selections = step.after_selections;
                last.open = step.open;
            }
            _ => self.past.push(step),
        }
    }

    /// The next edit starts a step of its own.
    pub(crate) fn close_last(&mut self) {
        if let Some(last) = self.past.last_mut() {
            last.open = false;
        }
    }

    pub(crate) fn can_undo(&self) -> bool {
        !self.past.is_empty()
    }

    pub(crate) fn can_redo(&self) -> bool {
        !self.future.is_empty()
    }

    /// Moves the last step to the redo stack and returns it.
    pub(crate) fn undo(&mut self) -> Option<&UndoStep> {
        let mut step = self.past.pop()?;
        step.open = false;
        self.future.push(step);
        self.future.last()
    }

    /// Moves the last undone step back and returns it.
    pub(crate) fn redo(&mut self) -> Option<&UndoStep> {
        self.past.push(self.future.pop()?);
        self.past.last()
    }
}
