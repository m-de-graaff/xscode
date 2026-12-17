//! All cursors of an editor. Follows VS Code 1.150.0's
//! `src/vs/editor/common/cursor/cursorCollection.ts`.

use buffer::{Position, Selection};

use crate::cursor::Cursor;

/// `editor.multiCursorLimit`.
const MAX_CURSORS: usize = 10_000;

/// One or more cursors. The first is the primary one: it stays when the others go.
#[derive(Debug, Clone)]
pub(crate) struct Cursors {
    list: Vec<Cursor>,
    /// Place in `list` of the cursor that was added last. Dragging with Alt moves this one.
    last_added: usize,
}

impl Cursors {
    pub(crate) fn new() -> Self {
        Self {
            list: vec![Cursor::at(Position::new(1, 1))],
            last_added: 0,
        }
    }

    pub(crate) fn primary(&self) -> Cursor {
        self.list[0]
    }

    pub(crate) fn all(&self) -> &[Cursor] {
        &self.list
    }

    pub(crate) fn last_added(&self) -> usize {
        self.last_added
    }

    pub(crate) fn selections(&self) -> Vec<Selection> {
        self.list.iter().map(Cursor::selection).collect()
    }

    /// Replaces all cursors, and merges the ones that overlap. Does nothing for an empty list.
    pub(crate) fn set(&mut self, mut list: Vec<Cursor>) {
        if list.is_empty() {
            return;
        }
        list.truncate(MAX_CURSORS);
        if list.len() > self.list.len() {
            self.last_added = list.len() - 1;
        }
        self.last_added = self.last_added.min(list.len() - 1);
        self.list = list;
        self.merge_overlapping();
    }

    /// Merges cursors that overlap, or that touch when one of them has no selection. The one
    /// that comes first in the list keeps its place in it.
    fn merge_overlapping(&mut self) {
        if self.list.len() == 1 {
            return;
        }
        let start = |cursor: &Cursor| {
            let range = cursor.selection().range();
            (range.start, range.end)
        };
        let mut order: Vec<usize> = (0..self.list.len()).collect();
        order.sort_by_key(|index| start(&self.list[*index]));

        let mut gone = vec![false; self.list.len()];
        let mut current = order[0];
        for next in order.into_iter().skip(1) {
            let (a, b) = (self.list[current].selection(), self.list[next].selection());
            let (first, second) = (a.range(), b.range());
            let overlap = if first.is_empty() || second.is_empty() {
                second.start <= first.end
            } else {
                second.start < first.end
            };
            if !overlap {
                current = next;
                continue;
            }
            let (winner, loser) = (current.min(next), current.max(next));
            if a != b {
                // The cursor the user is dragging decides the direction.
                let decides = if loser == self.last_added {
                    self.last_added = winner;
                    loser
                } else {
                    winner
                };
                let decides = self.list[decides].selection();
                let (from, to) = (first.start, first.end.max(second.end));
                let merged = if decides.anchor <= decides.head {
                    Selection::new(from, to)
                } else {
                    Selection::new(to, from)
                };
                self.list[winner] = Cursor::from_selection(merged);
            }
            gone[loser] = true;
            current = winner;
        }

        let gone_before = gone[..self.last_added].iter().filter(|gone| **gone).count();
        let last_gone = usize::from(gone[self.last_added]);
        self.last_added = self.last_added.saturating_sub(gone_before + last_gone);
        let mut gone = gone.into_iter();
        self.list.retain(|_| gone.next() != Some(true));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Selections on line 1, as (anchor, head) columns.
    fn merged(selections: &[(usize, usize)]) -> Vec<(usize, usize)> {
        let mut cursors = Cursors::new();
        let at = |column| Position::new(1, column);
        cursors.set(
            selections
                .iter()
                .map(|(anchor, head)| {
                    Cursor::from_selection(Selection::new(at(*anchor), at(*head)))
                })
                .collect(),
        );
        cursors
            .selections()
            .iter()
            .map(|selection| (selection.anchor.column, selection.head.column))
            .collect()
    }

    #[test]
    fn selections_merge_when_they_overlap() {
        assert_eq!(merged(&[(1, 4), (4, 7)]), [(1, 4), (4, 7)], "only touching");
        assert_eq!(merged(&[(1, 5), (4, 7)]), [(1, 7)]);
        assert_eq!(merged(&[(1, 4), (4, 4)]), [(1, 4)], "touching a cursor");
        assert_eq!(merged(&[(3, 3), (3, 3)]), [(3, 3)]);
        assert_eq!(merged(&[(1, 9), (3, 4), (5, 6)]), [(1, 9)]);
    }

    #[test]
    fn the_first_cursor_keeps_its_place() {
        assert_eq!(merged(&[(9, 12), (1, 3), (2, 5)]), [(9, 12), (1, 5)]);
        // The last added one decides the direction.
        assert_eq!(merged(&[(1, 5), (7, 4)]), [(7, 1)]);
    }

    #[test]
    fn no_more_than_ten_thousand_cursors() {
        let all: Vec<_> = (1..=10_001)
            .map(|column| (2 * column, 2 * column))
            .collect();
        assert_eq!(merged(&all).len(), 10_000);
    }
}
