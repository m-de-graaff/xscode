//! Positions, ranges and selections. Follows VS Code's
//! `src/vs/editor/common/core/{position,range,selection}.ts`.

/// A place between two chars. `line` and `column` start at 1; `column` counts chars.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Position {
    pub line: usize,
    pub column: usize,
}

impl Position {
    pub fn new(line: usize, column: usize) -> Self {
        Self { line, column }
    }
}

/// The text from `start` up to `end`. The constructors put the two in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Range {
    pub start: Position,
    pub end: Position,
}

impl Range {
    pub fn new(start_line: usize, start_column: usize, end_line: usize, end_column: usize) -> Self {
        Self::between(
            Position::new(start_line, start_column),
            Position::new(end_line, end_column),
        )
    }

    /// The range between two positions, given in either order.
    pub fn between(a: Position, b: Position) -> Self {
        Self {
            start: a.min(b),
            end: a.max(b),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.start == self.end
    }
}

/// A cursor and what it has selected: from `anchor`, where selecting began, to `head`, where the
/// cursor is. Either can come first in the text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Selection {
    pub anchor: Position,
    pub head: Position,
}

impl Selection {
    pub fn new(anchor: Position, head: Position) -> Self {
        Self { anchor, head }
    }

    /// A cursor at `at` with nothing selected.
    pub fn cursor(at: Position) -> Self {
        Self::new(at, at)
    }

    pub fn range(&self) -> Range {
        Range::between(self.anchor, self.head)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_range_puts_its_ends_in_order() {
        assert_eq!(Range::new(2, 5, 1, 9), Range::new(1, 9, 2, 5));
        assert_eq!(Range::new(1, 9, 1, 2), Range::new(1, 2, 1, 9));
        assert!(Range::new(3, 4, 3, 4).is_empty());
    }

    #[test]
    fn a_selection_made_backwards_covers_the_same_range() {
        let (a, b) = (Position::new(1, 4), Position::new(2, 2));
        assert_eq!(Selection::new(b, a).range(), Selection::new(a, b).range());
        assert!(Selection::cursor(a).range().is_empty());
    }
}
