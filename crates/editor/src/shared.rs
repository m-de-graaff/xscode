//! One text in several editors, as VS Code's text model is shown by an editor in each group that
//! has it open. Each editor keeps its own copy of the text and its undo history, so the text can
//! be read without a borrow; every change to them is written to a log the editors share, and an
//! editor takes the changes of the others with [`Editor::sync`]. Their copies stay equal, as each
//! applies the same changes in the same order. Their cursors, scroll, folds and find are their own.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use buffer::{Edit, Eol, Selection};

use crate::Editor;

/// A change to the text or its undo history.
#[derive(Debug, Clone)]
pub(crate) enum ModelOp {
    Edits {
        before: Option<Vec<Selection>>,
        edits: Vec<Edit>,
        after: Option<Vec<Selection>>,
    },
    Eol(Eol),
    UndoStop,
    Undo,
    Redo,
}

/// The changes some editor has not taken yet.
#[derive(Debug, Default)]
struct Log {
    ops: VecDeque<ModelOp>,
    /// The number of the first op in `ops`.
    first: usize,
    /// Each editor, and the number of the first op it has not taken.
    seen: Vec<(u64, usize)>,
    next_id: u64,
}

impl Log {
    fn end(&self) -> usize {
        self.first + self.ops.len()
    }

    fn join(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        self.seen.push((id, self.end()));
        id
    }

    fn seen_mut(&mut self, id: u64) -> &mut usize {
        let at = self.seen.iter().position(|(other, _)| *other == id);
        &mut self.seen[at.expect("a member of the log")].1
    }

    /// Forgets what every editor took.
    fn trim(&mut self) {
        let oldest = self.seen.iter().map(|(_, seen)| *seen).min();
        let oldest = oldest.unwrap_or(self.end());
        while self.first < oldest {
            self.ops.pop_front();
            self.first += 1;
        }
    }
}

/// An editor's place in the log it shares with its twins.
#[derive(Debug)]
pub(crate) struct Link {
    log: Rc<RefCell<Log>>,
    id: u64,
}

impl Drop for Link {
    fn drop(&mut self) {
        let mut log = self.log.borrow_mut();
        log.seen.retain(|(id, _)| *id != self.id);
        log.trim();
    }
}

impl Editor {
    /// Another editor on the same text, with its undo history, these cursors and these options.
    /// What either changes reaches the other at its next [`sync`](Self::sync).
    pub fn twin(&mut self) -> Editor {
        let log = match &self.link {
            Some(link) => link.log.clone(),
            None => {
                let log = Rc::new(RefCell::new(Log::default()));
                let id = log.borrow_mut().join();
                self.link = Some(Link {
                    log: log.clone(),
                    id,
                });
                log
            }
        };
        let mut twin = self.duplicate();
        let id = log.borrow_mut().join();
        twin.link = Some(Link { log, id });
        twin
    }

    /// Takes the changes its twins made since the last call. Its cursors move with their text.
    /// Returns whether there were any.
    pub fn sync(&mut self) -> bool {
        let Some(link) = &self.link else {
            return false;
        };
        let ops: Vec<ModelOp> = {
            let mut log = link.log.borrow_mut();
            let end = log.end();
            let seen = std::mem::replace(log.seen_mut(link.id), end);
            let first = log.first;
            let ops = log.ops.range(seen - first..).cloned().collect();
            log.trim();
            ops
        };
        if ops.is_empty() {
            return false;
        }
        for op in ops {
            self.replay(op);
        }
        true
    }

    /// Writes a change this editor made to the log, for its twins.
    pub(crate) fn record(&mut self, op: ModelOp) {
        let Some(link) = &self.link else { return };
        let mut log = link.log.borrow_mut();
        if log.seen.len() < 2 {
            return;
        }
        let end = log.end();
        debug_assert_eq!(
            *log.seen_mut(link.id),
            end,
            "an editor changed the text before it took its twins' changes"
        );
        if matches!(op, ModelOp::UndoStop) && matches!(log.ops.back(), Some(ModelOp::UndoStop)) {
            return;
        }
        log.ops.push_back(op);
        let end = log.end();
        *log.seen_mut(link.id) = end;
        log.trim();
    }

    /// How many changes in the log some twin has not taken.
    #[cfg(test)]
    pub(crate) fn unsynced_ops(&self) -> usize {
        self.link
            .as_ref()
            .map_or(0, |link| link.log.borrow().ops.len())
    }
}

#[cfg(test)]
mod tests {
    use buffer::{Eol, Position, Selection, TextBuffer};

    use crate::{Editor, EditorOptions};

    fn editor(text: &str) -> Editor {
        Editor::new(TextBuffer::new(text, Eol::Lf), EditorOptions::default())
    }

    fn at(line: usize, column: usize) -> Selection {
        Selection::cursor(Position::new(line, column))
    }

    #[test]
    fn an_edit_in_one_editor_shows_in_its_twin_whose_cursors_follow_their_text() {
        let mut first = editor("hello\nworld");
        let mut second = first.twin();
        second.set_selections(&[at(2, 3)]);
        first.set_selections(&[at(1, 1)]);
        first.type_text("ab\n");
        assert!(second.sync());
        assert_eq!(second.buffer().text(), "ab\nhello\nworld");
        assert_eq!(second.selections(), [at(3, 3)]);
        assert_eq!(second.view_row_count(), 3);
        // Nothing more to take.
        assert!(!second.sync());
        assert_eq!(first.selections(), [at(2, 1)]);
    }

    #[test]
    fn undo_in_either_editor_takes_back_the_edit_in_both() {
        let mut first = editor("hello");
        let mut second = first.twin();
        first.set_selections(&[at(1, 6)]);
        first.type_text("!");
        second.sync();
        let edited = first.alternative_version();
        assert_eq!(second.alternative_version(), edited);

        second.undo();
        assert_eq!(second.buffer().text(), "hello");
        first.sync();
        assert_eq!(first.buffer().text(), "hello");
        // The file is as saved again in both.
        assert_eq!(first.alternative_version(), second.alternative_version());
        assert_ne!(first.alternative_version(), edited);

        first.redo();
        second.sync();
        assert_eq!(second.buffer().text(), "hello!");
        assert_eq!(second.alternative_version(), edited);
    }

    #[test]
    fn a_twin_starts_with_the_text_its_undo_history_and_the_cursors() {
        let mut first = editor("one");
        first.set_selections(&[at(1, 4)]);
        first.type_text(" two");
        let mut second = first.twin();
        assert_eq!(second.selections(), first.selections());
        second.undo();
        assert_eq!(second.buffer().text(), "one");
    }

    #[test]
    fn typing_in_both_keeps_one_text() {
        let mut first = editor("ab");
        let mut second = first.twin();
        first.set_selections(&[at(1, 1)]);
        second.set_selections(&[at(1, 3)]);
        first.type_text("x");
        second.sync();
        second.type_text("y");
        first.sync();
        assert_eq!(first.buffer().text(), "xaby");
        assert_eq!(second.buffer().text(), "xaby");
        // Each undoes the last step of the one text, whoever made it.
        first.undo();
        second.sync();
        assert_eq!(second.buffer().text(), "xab");
    }

    #[test]
    fn a_change_of_line_ending_reaches_the_twin() {
        let mut first = editor("a\nb");
        let mut second = first.twin();
        first.set_eol(Eol::CrLf);
        second.sync();
        assert_eq!(second.buffer().eol(), Eol::CrLf);
        assert_eq!(second.buffer().text(), "a\r\nb");
    }

    #[test]
    fn what_every_twin_took_is_forgotten() {
        let mut first = editor("a");
        let mut second = first.twin();
        first.type_text("b");
        assert!(first.unsynced_ops() > 0);
        second.sync();
        assert_eq!(first.unsynced_ops(), 0);
        drop(second);
        first.type_text("c");
        // Nobody else is left to take it.
        assert_eq!(first.unsynced_ops(), 0);
    }
}
