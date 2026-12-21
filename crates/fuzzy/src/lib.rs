//! Fuzzy matching for quick open, the command palette and the other pickers. `scorer.rs` scores
//! items on nucleo as VS Code 1.150.0's `fuzzyScorer.ts` orders them, and `compareAnything` of
//! `src/vs/base/common/comparers.ts` (MIT, Copyright (c) Microsoft Corporation) breaks its ties.
//! P20's port of `matchesFuzzy` went in P23: every picker filters by score.

mod scorer;

pub use scorer::{
    Item, ItemScore, PreparedQuery, QueryPiece, Scorer, compare_item_scores, prepare_query,
};

use std::cmp::Ordering;

/// The order of two labels that both match `look_for`, lowercase: those that start with it first,
/// the shorter of those first; then those that end with it; then by name, runs of digits by value
/// (`compareAnything`, its `compareFileNames` and `localeCompare` without a locale's rules).
pub fn compare_anything(one: &str, other: &str, look_for: &str) -> Ordering {
    let (one, other) = (one.to_lowercase(), other.to_lowercase());
    let (one_prefix, other_prefix) = (one.starts_with(look_for), other.starts_with(look_for));
    if one_prefix != other_prefix {
        return if one_prefix {
            Ordering::Less
        } else {
            Ordering::Greater
        };
    }
    if one_prefix && one.chars().count() != other.chars().count() {
        return one.chars().count().cmp(&other.chars().count());
    }
    let (one_suffix, other_suffix) = (one.ends_with(look_for), other.ends_with(look_for));
    if one_suffix != other_suffix {
        return if one_suffix {
            Ordering::Less
        } else {
            Ordering::Greater
        };
    }
    compare_names(&one, &other)
}

/// By text, runs of digits by their value.
fn compare_names(a: &str, b: &str) -> Ordering {
    let (mut a, mut b) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (a.peek().copied(), b.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                let number = |chars: &mut std::iter::Peekable<std::str::Chars>| {
                    let mut digits = String::new();
                    while let Some(c) = chars.peek().filter(|c| c.is_ascii_digit()) {
                        digits.push(*c);
                        chars.next();
                    }
                    digits
                };
                let (x, y) = (number(&mut a), number(&mut b));
                let (x, y) = (x.trim_start_matches('0'), y.trim_start_matches('0'));
                let order = x.len().cmp(&y.len()).then_with(|| x.cmp(y));
                if order != Ordering::Equal {
                    return order;
                }
            }
            (Some(x), Some(y)) => {
                if x != y {
                    return x.cmp(&y);
                }
                a.next();
                b.next();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_that_start_with_the_text_come_first() {
        let mut labels = vec!["JavaScript", "Java", "Jade", "JSON"];
        labels.sort_by(|a, b| compare_anything(a, b, "ja"));
        assert_eq!(labels, ["Jade", "Java", "JavaScript", "JSON"]);
        let mut labels = vec!["file10", "file9", "afile"];
        labels.sort_by(|a, b| compare_anything(a, b, "file"));
        assert_eq!(labels, ["file9", "file10", "afile"]);
    }
}
