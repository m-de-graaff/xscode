//! Merging the changes of consecutive edits, so that one undo takes back a whole run of typing.
//! Follows `TextChangeCompressor` in VS Code's `src/vs/editor/common/core/textChange.ts`.

use crate::text_change::{TextChange, shift};

/// Merges two edits made one after the other into one. `prev` turned text A into text B and
/// `curr` turned B into C; the result turns A into C. Each list is sorted by position and its
/// changes do not overlap, and so is the result.
pub(crate) fn compress(prev: Vec<TextChange>, curr: Vec<TextChange>) -> Vec<TextChange> {
    let mut out = Merged::default();
    let (mut prev, mut curr) = (prev.into_iter(), curr.into_iter());
    let (mut next_prev, mut next_curr) = (prev.next(), curr.next());

    loop {
        // In B, a change of `prev` covers its new text and a change of `curr` its old text.
        let (p, c) = match (next_prev.take(), next_curr.take()) {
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

        if c.old_end() <= p.new_position {
            out.push_curr(c);
            (next_prev, next_curr) = (Some(p), curr.next());
        } else if p.new_end() <= c.old_position {
            out.push_prev(p);
            (next_prev, next_curr) = (prev.next(), Some(c));
        } else if c.old_position < p.new_position {
            let at = p.new_position - c.old_position;
            let (before, rest) = c.split_old(at);
            out.push_curr(before);
            (next_prev, next_curr) = (Some(p), Some(rest));
        } else if p.new_position < c.old_position {
            let at = c.old_position - p.new_position;
            let (before, rest) = p.split_new(at);
            out.push_prev(before);
            (next_prev, next_curr) = (Some(rest), Some(c));
        } else {
            // Both start at the same place: merge as much as the shorter one covers.
            let (p_len, c_len) = (p.new_len(), c.old_len());
            if c_len < p_len {
                let (p, rest) = p.split_new(c_len);
                out.push_both(p, c);
                (next_prev, next_curr) = (Some(rest), curr.next());
            } else if p_len < c_len {
                let (c, rest) = c.split_old(p_len);
                out.push_both(p, c);
                (next_prev, next_curr) = (prev.next(), Some(rest));
            } else {
                out.push_both(p, c);
                (next_prev, next_curr) = (prev.next(), curr.next());
            }
        }
    }

    out.changes
        .retain(|change| change.old_text != change.new_text);
    out.changes
}

/// The changes merged so far, and how much longer (or shorter) each edit has made the text.
#[derive(Default)]
struct Merged {
    changes: Vec<TextChange>,
    prev_delta: isize,
    curr_delta: isize,
}

impl Merged {
    fn push_prev(&mut self, mut change: TextChange) {
        self.prev_delta += change.delta();
        change.new_position = shift(change.new_position, self.curr_delta);
        self.push(change);
    }

    fn push_curr(&mut self, mut change: TextChange) {
        self.curr_delta += change.delta();
        change.old_position = shift(change.old_position, -self.prev_delta);
        self.push(change);
    }

    fn push_both(&mut self, prev: TextChange, curr: TextChange) {
        self.prev_delta += prev.delta();
        self.curr_delta += curr.delta();
        self.push(TextChange {
            old_position: prev.old_position,
            old_text: prev.old_text,
            new_position: curr.new_position,
            new_text: curr.new_text,
        });
    }

    /// Adds a change, joined to the one before it when they touch.
    fn push(&mut self, change: TextChange) {
        match self.changes.last_mut() {
            Some(last) if last.old_end() == change.old_position => {
                last.old_text.push_str(&change.old_text);
                last.new_text.push_str(&change.new_text);
            }
            _ => self.changes.push(change),
        }
    }
}

impl TextChange {
    /// Splits the new text after `at` chars. The first part keeps all the old text.
    fn split_new(mut self, at: usize) -> (Self, Self) {
        let rest = Self {
            old_position: self.old_end(),
            old_text: String::new(),
            new_position: self.new_position + at,
            new_text: self.new_text.split_off(byte_of_char(&self.new_text, at)),
        };
        (self, rest)
    }

    /// Splits the old text after `at` chars. The first part keeps all the new text.
    fn split_old(mut self, at: usize) -> (Self, Self) {
        let rest = Self {
            old_position: self.old_position + at,
            old_text: self.old_text.split_off(byte_of_char(&self.old_text, at)),
            new_position: self.new_end(),
            new_text: String::new(),
        };
        (self, rest)
    }
}

fn byte_of_char(text: &str, at: usize) -> usize {
    text.char_indices().nth(at).map_or(text.len(), |(i, _)| i)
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
