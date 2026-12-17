//! Merging the changes of consecutive edits, so that one undo takes back a whole run of typing.
//! Follows `TextChangeCompressor` in VS Code's `src/vs/editor/common/core/textChange.ts`.

use crate::text_change::{TextChange, shift};

/// Merges two edits made one after the other into one. `prev` turned text A into text B and
/// `curr` turned B into C; the result turns A into C. Each list is sorted by position and its
/// changes do not overlap, and so is the result.
pub(crate) fn compress(prev: Vec<TextChange>, curr: Vec<TextChange>) -> Vec<TextChange> {
    let mut out = Merged::default();
    let mut prev = prev.iter().map(Piece::new);
    let mut curr = curr.iter().map(Piece::new);
    let (mut next_prev, mut next_curr) = (prev.next(), curr.next());

    loop {
        // In B, a change of `prev` covers its new text and a change of `curr` its old text.
        let (p, c) = match (next_prev, next_curr) {
            (None, None) => break,
            (Some(p), None) => {
                out.push_prev(p);
                next_prev = prev.next();
                continue;
            }
            (None, Some(c)) => {
                out.push_curr(c);
                next_curr = curr.next();
                continue;
            }
            (Some(p), Some(c)) => (p, c),
        };

        if c.old.end() <= p.new.position {
            out.push_curr(c);
            next_curr = curr.next();
        } else if p.new.end() <= c.old.position {
            out.push_prev(p);
            next_prev = prev.next();
        } else if c.old.position < p.new.position {
            let (before, rest) = c.split_old(p.new.position - c.old.position);
            out.push_curr(before);
            next_curr = Some(rest);
        } else if p.new.position < c.old.position {
            let (before, rest) = p.split_new(c.old.position - p.new.position);
            out.push_prev(before);
            next_prev = Some(rest);
        } else if c.old.len < p.new.len {
            // Both start at the same place: merge as much as the shorter one covers.
            let (p, rest) = p.split_new(c.old.len);
            out.push_both(p, c);
            (next_prev, next_curr) = (Some(rest), curr.next());
        } else if p.new.len < c.old.len {
            let (c, rest) = c.split_old(p.new.len);
            out.push_both(p, c);
            (next_prev, next_curr) = (prev.next(), Some(rest));
        } else {
            out.push_both(p, c);
            (next_prev, next_curr) = (prev.next(), curr.next());
        }
    }

    out.changes
        .retain(|change| change.old_text != change.new_text);
    out.changes
}

/// A text with its offset and length in chars. Counting chars and copying text at every split
/// would make merging many changes with a large one quadratic.
#[derive(Clone, Copy)]
struct Span<'a> {
    position: usize,
    len: usize,
    text: &'a str,
}

impl<'a> Span<'a> {
    fn new(position: usize, text: &'a str) -> Self {
        Self {
            position,
            len: text.chars().count(),
            text,
        }
    }

    fn end(&self) -> usize {
        self.position + self.len
    }

    /// Splits after `at` chars, reading only those.
    fn split(self, at: usize) -> (Self, Self) {
        let byte = self.text.char_indices().nth(at);
        let (before, rest) = self
            .text
            .split_at(byte.map_or(self.text.len(), |(byte, _)| byte));
        let before = Self {
            len: at,
            text: before,
            ..self
        };
        let rest = Self {
            position: self.position + at,
            len: self.len - at,
            text: rest,
        };
        (before, rest)
    }

    /// Nothing, at the end of this text.
    fn empty_after(&self) -> Self {
        Self {
            position: self.end(),
            len: 0,
            text: "",
        }
    }
}

/// A [`TextChange`], or a part of one.
#[derive(Clone, Copy)]
struct Piece<'a> {
    old: Span<'a>,
    new: Span<'a>,
}

impl<'a> Piece<'a> {
    fn new(change: &'a TextChange) -> Self {
        Self {
            old: Span::new(change.old_position, &change.old_text),
            new: Span::new(change.new_position, &change.new_text),
        }
    }

    /// How many chars longer (or shorter) this makes the text.
    fn delta(&self) -> isize {
        self.new.len as isize - self.old.len as isize
    }

    /// Splits the new text after `at` chars. The first part keeps all the old text.
    fn split_new(self, at: usize) -> (Self, Self) {
        let (before, rest) = self.new.split(at);
        let old = self.old.empty_after();
        (
            Self {
                new: before,
                ..self
            },
            Self { old, new: rest },
        )
    }

    /// Splits the old text after `at` chars. The first part keeps all the new text.
    fn split_old(self, at: usize) -> (Self, Self) {
        let (before, rest) = self.old.split(at);
        let new = self.new.empty_after();
        (
            Self {
                old: before,
                ..self
            },
            Self { old: rest, new },
        )
    }
}

/// The changes merged so far, and how much longer (or shorter) each edit has made the text.
#[derive(Default)]
struct Merged {
    changes: Vec<TextChange>,
    /// Where the old text of the last change ends.
    old_end: usize,
    prev_delta: isize,
    curr_delta: isize,
}

impl Merged {
    fn push_prev(&mut self, mut piece: Piece) {
        self.prev_delta += piece.delta();
        piece.new.position = shift(piece.new.position, self.curr_delta);
        self.push(piece);
    }

    fn push_curr(&mut self, mut piece: Piece) {
        self.curr_delta += piece.delta();
        piece.old.position = shift(piece.old.position, -self.prev_delta);
        self.push(piece);
    }

    fn push_both(&mut self, prev: Piece, curr: Piece) {
        self.prev_delta += prev.delta();
        self.curr_delta += curr.delta();
        self.push(Piece {
            old: prev.old,
            new: curr.new,
        });
    }

    /// Adds a change, joined to the one before it when they touch.
    fn push(&mut self, piece: Piece) {
        match self.changes.last_mut() {
            Some(last) if self.old_end == piece.old.position => {
                last.old_text.push_str(piece.old.text);
                last.new_text.push_str(piece.new.text);
            }
            _ => self.changes.push(TextChange {
                old_position: piece.old.position,
                old_text: piece.old.text.into(),
                new_position: piece.new.position,
                new_text: piece.new.text.into(),
            }),
        }
        self.old_end = piece.old.end();
    }
}

#[cfg(test)]
mod tests {
    //! Ported from VS Code 1.150.0, `src/vs/editor/test/common/model/textChange.test.ts`
    //! (MIT, Copyright (c) Microsoft Corporation). Its serialization test is the undo test
    //! `issue_118041_undo_restores_a_zero_width_char` in `tests/undo.rs`.

    use super::*;
    use proptest::prelude::*;

    /// Offset, length and new text, all in chars.
    type Edit<'a> = (usize, usize, &'a str);

    /// Applies edits that are sorted by offset, last one first.
    fn apply(text: &str, edits: &[Edit]) -> String {
        let mut chars: Vec<char> = text.chars().collect();
        for &(offset, len, new) in edits.iter().rev() {
            chars.splice(offset..offset + len, new.chars());
        }
        chars.into_iter().collect()
    }

    fn changes(text: &str, edits: &[Edit]) -> Vec<TextChange> {
        let chars: Vec<char> = text.chars().collect();
        let mut delta = 0;
        let change = |&(offset, len, new): &Edit| {
            let change = TextChange {
                old_position: offset,
                old_text: chars[offset..offset + len].iter().collect(),
                new_position: shift(offset, delta),
                new_text: new.into(),
            };
            delta += change.delta();
            change
        };
        edits.iter().map(change).collect()
    }

    fn check(text: &str, first: &[Edit], second: &[Edit]) {
        let between = apply(text, first);
        let end = apply(&between, second);
        let merged = compress(changes(text, first), changes(&between, second));

        let redo: Vec<Edit> = merged
            .iter()
            .map(|c| (c.old_position, c.old_len(), c.new_text.as_str()))
            .collect();
        assert_eq!(apply(text, &redo), end);

        let undo: Vec<Edit> = merged
            .iter()
            .map(|c| (c.new_position, c.new_len(), c.old_text.as_str()))
            .collect();
        assert_eq!(apply(&end, &undo), text);
    }

    #[test]
    fn simple_1() {
        check("", &[(0, 0, "h")], &[(1, 0, "e")]);
    }

    #[test]
    fn simple_2() {
        check("|", &[(0, 0, "h")], &[(2, 0, "e")]);
    }

    #[test]
    fn complex_1() {
        check(
            "abcdefghij",
            &[(0, 3, "qh"), (5, 0, "1"), (8, 2, "X")],
            &[(1, 0, "Z"), (3, 3, "Y")],
        );
    }

    #[test]
    fn gen_1() {
        check("kxm", &[(0, 1, "tod_neu")], &[(1, 2, "sag_e")]);
    }

    #[test]
    fn gen_2() {
        check("kpb_r_v", &[(5, 2, "a_jvf_l")], &[(10, 2, "w")]);
    }

    #[test]
    fn gen_3() {
        check("slu_w", &[(4, 1, "_wfw")], &[(3, 5, "")]);
    }

    #[test]
    fn gen_4() {
        check("_e", &[(2, 0, "zo_b")], &[(1, 3, "tra")]);
    }

    #[test]
    fn gen_5() {
        check("ssn_", &[(0, 2, "tat_nwe")], &[(2, 6, "jm")]);
    }

    #[test]
    fn gen_6() {
        check("kl_nru", &[(4, 1, "")], &[(1, 4, "__ut")]);
    }

    #[test]
    fn typing_merges_into_one_change() {
        let merged = compress(
            changes("ab", &[(1, 0, "h")]),
            changes("ahb", &[(2, 0, "é")]),
        );
        assert_eq!(merged, changes("ab", &[(1, 0, "hé")]));
    }

    #[test]
    fn typing_and_deleting_it_again_leaves_nothing() {
        let merged = compress(changes("ab", &[(1, 0, "x")]), changes("axb", &[(1, 1, "")]));
        assert_eq!(merged, []);
    }

    /// A replace-all and then a formatter that replaces the whole text, and the other way around.
    /// Takes minutes when every change goes over the rest of the large text again.
    #[test]
    fn many_changes_merge_with_a_large_one() {
        let count = 100_000;
        let a = "a23456789\n".repeat(count);
        let b = "bc23456789\n".repeat(count);
        let many = |old: &str, new: &str, old_stride, new_stride| -> Vec<TextChange> {
            (0..count)
                .map(|i| TextChange {
                    old_position: i * old_stride,
                    old_text: old.into(),
                    new_position: i * new_stride,
                    new_text: new.into(),
                })
                .collect()
        };
        let whole = |old: &str, new: &str| {
            vec![TextChange {
                old_position: 0,
                old_text: old.into(),
                new_position: 0,
                new_text: new.into(),
            }]
        };
        let merged = compress(many("a", "bc", 10, 11), whole(&b, "x"));
        assert!(merged == whole(&a, "x"), "many changes first");
        let merged = compress(whole("x", &a), many("a", "bc", 10, 11));
        assert!(merged == whole("x", &b), "the large change first");
    }

    /// Turns random fractions into sorted edits of a text of `len` chars.
    fn edits(picks: &[(f64, f64, String)], len: usize) -> Vec<Edit<'_>> {
        let mut max = len;
        let mut edits = Vec::new();
        for (offset, length, text) in picks {
            let start = (offset * max as f64) as usize;
            let length = (length * (max - start) as f64) as usize;
            edits.push((start, length, text.as_str()));
            max = start;
        }
        edits.reverse();
        edits
    }

    fn picks() -> impl Strategy<Value = Vec<(f64, f64, String)>> {
        prop::collection::vec((0.0..=1.0, 0.0..=1.0, "[a-cé📚\r\n]{0,6}"), 1..=5)
    }

    proptest! {
        /// VS Code's `GeneratedTest`, which it leaves switched off.
        #[test]
        fn random_edits(text in "[a-zé📚\r\n]{0,60}", first in picks(), second in picks()) {
            let first = edits(&first, text.chars().count());
            let between = apply(&text, &first);
            let second = edits(&second, between.chars().count());
            check(&text, &first, &second);
        }
    }
}
