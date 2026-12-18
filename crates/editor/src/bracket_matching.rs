//! Go to Bracket, Select to Bracket, Remove Brackets, and the brackets highlighted at the
//! cursors. Follows VS Code 1.150.0's
//! `src/vs/editor/contrib/bracketMatching/browser/bracketMatching.ts` (MIT, Copyright (c)
//! Microsoft Corporation).

use buffer::{Edit, Position, Range, Selection};

use crate::Editor;
use crate::cursor::Cursor;
use crate::options::MatchBrackets;

/// Over this many selections, no brackets are highlighted.
const MAX_HIGHLIGHT_SELECTIONS: usize = 100;

impl Editor {
    /// The pair at `at`, or the pair around it, or the pair of the next bracket.
    fn bracket_target(&self, at: Position, next_pair: bool) -> Option<(Range, Range)> {
        let pairs = self.bracket_pairs()?;
        pairs.match_bracket(at).or_else(|| {
            pairs.enclosing(at).or_else(|| {
                let next = pairs.first_after(at)?;
                if next_pair {
                    pairs.match_bracket(next.start)
                } else {
                    Some((next, next))
                }
            })
        })
    }

    /// `editor.action.jumpToBracket`: from a bracket to its pair, else to the closing bracket
    /// around the cursor, else to the next bracket.
    pub fn jump_to_bracket(&mut self) {
        let cursors: Vec<Cursor> = self
            .selections()
            .into_iter()
            .map(|selection| {
                let at = selection.range().start;
                let to = self.bracket_target(at, false).map(|(open, close)| {
                    let contains = |range: Range| range.start <= at && at <= range.end;
                    if open == close {
                        // The next bracket.
                        open.start
                    } else if contains(open) && !contains(close) {
                        close.start
                    } else if contains(close) {
                        open.start
                    } else {
                        // Around the cursor.
                        close.start
                    }
                });
                Cursor::at(to.unwrap_or(at))
            })
            .collect();
        self.move_cursors_to(cursors);
    }

    /// `editor.action.selectToBracket`: selects a pair and what is between, or only what is
    /// between without `select_brackets`. From a closing bracket, backwards.
    pub fn select_to_bracket(&mut self, select_brackets: bool) {
        let selections: Vec<Selection> = self
            .selections()
            .into_iter()
            .filter_map(|selection| {
                let at = selection.range().start;
                let (open, close) = self.bracket_target(at, true)?;
                let (open, close) = if open.start <= close.start {
                    (open, close)
                } else {
                    (close, open)
                };
                let (from, to) = if select_brackets {
                    (open.start, close.end)
                } else {
                    (open.end, close.start)
                };
                let backwards = close.start <= at && at <= close.end;
                Some(if backwards {
                    Selection::new(to, from)
                } else {
                    Selection::new(from, to)
                })
            })
            .collect();
        if !selections.is_empty() {
            let cursors = selections.into_iter().map(Cursor::from_selection).collect();
            self.move_cursors_to(cursors);
        }
    }

    /// `editor.action.removeBrackets`: removes the pair at each cursor, or the pair around it, in
    /// one undo step.
    pub fn remove_brackets(&mut self) {
        let Some(pairs) = self.bracket_pairs() else {
            return;
        };
        let mut edits: Vec<Edit> = Vec::new();
        for selection in self.selections() {
            let at = selection.head;
            if let Some((open, close)) = pairs.match_bracket(at).or_else(|| pairs.enclosing(at)) {
                for range in [open, close] {
                    if !edits.iter().any(|edit| edit.range == range) {
                        edits.push(Edit::new(range, ""));
                    }
                }
            }
        }
        if edits.is_empty() {
            return;
        }
        self.model.push_undo_stop();
        self.edit(&edits);
        self.model.push_undo_stop();
    }

    /// The pairs to highlight, with `editor.matchBrackets`: the pair at each cursor, or with
    /// `always` the pair around it. Sorted by the cursors, none for a selection.
    pub fn matching_brackets(&self) -> Vec<(Range, Range)> {
        let mode = self.options().match_brackets;
        let selections = self.selections();
        if mode == MatchBrackets::Never || selections.len() > MAX_HIGHLIGHT_SELECTIONS {
            return Vec::new();
        }
        let Some(pairs) = self.bracket_pairs() else {
            return Vec::new();
        };
        let mut cursors: Vec<Position> = selections
            .iter()
            .filter(|selection| selection.anchor == selection.head)
            .map(|selection| selection.head)
            .collect();
        cursors.sort();
        cursors.dedup();
        cursors
            .into_iter()
            .filter_map(|at| {
                pairs.match_bracket(at).or_else(|| {
                    (mode == MatchBrackets::Always)
                        .then(|| pairs.enclosing(at))
                        .flatten()
                })
            })
            .collect()
    }
}
