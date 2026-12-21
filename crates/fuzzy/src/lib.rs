//! Fuzzy matching for quick open and the command palette. Ports, from VS Code 1.150.0 (MIT,
//! Copyright (c) Microsoft Corporation), `matchesFuzzy` of `src/vs/base/common/filters.ts`, which
//! the quick pick filters its items with, and `compareAnything` of `comparers.ts`, which it sorts
//! them by. Positions count chars, where VS Code counts UTF-16 units. `scorer.rs` scores quick open's
//! files, commands and symbols on nucleo.

mod scorer;

pub use scorer::{
    Item, ItemScore, PreparedQuery, QueryPiece, Scorer, compare_item_scores, prepare_query,
};

use std::cmp::Ordering;
use std::ops::Range;

/// Where `word` matches `target`, as VS Code's quick pick highlights it: case ignored, `*` for
/// any text, as one piece (`convertSimple2RegExpPattern`); else at the starts of the words of a
/// camel-case name, such as `gtl` in `goToLine` (`matchesCamelCase`). `None` for no match, no
/// ranges for an empty `word`.
pub fn matches_fuzzy(word: &str, target: &str) -> Option<Vec<Range<usize>>> {
    if word.is_empty() {
        return Some(Vec::new());
    }
    if let Some(range) = matches_wildcard(word, target) {
        return Some(vec![range]);
    }
    matches_camel_case(word, target)
}

fn lower(c: char) -> char {
    c.to_lowercase().next().unwrap_or(c)
}

/// The first place a piece of `pieces` matches in `target` at or after `from`.
fn find(target: &[char], piece: &[char], from: usize) -> Option<usize> {
    (from..=target.len().checked_sub(piece.len())?)
        .find(|&start| target[start..start + piece.len()] == *piece)
}

/// The leftmost match of the pattern with `*` as `.*`, which goes as far as it can.
fn matches_wildcard(word: &str, target: &str) -> Option<Range<usize>> {
    let target: Vec<char> = target.chars().map(lower).collect();
    let pieces: Vec<Vec<char>> = word
        .split('*')
        .map(|piece| piece.chars().map(lower).collect())
        .collect();
    let (first, rest) = pieces.split_first()?;
    let mut start = 0;
    while let Some(at) = find(&target, first, start) {
        let mut end = at + first.len();
        let mut found = true;
        for (index, piece) in rest.iter().enumerate() {
            let last = index + 1 == rest.len();
            if last {
                // `.*` takes all it can: the last place the last piece fits.
                let latest =
                    (end..=target.len().saturating_sub(piece.len()))
                        .rev()
                        .find(|&start| {
                            start + piece.len() <= target.len()
                                && target[start..start + piece.len()] == **piece
                        });
                match latest {
                    Some(place) => end = place + piece.len(),
                    None => found = false,
                }
            } else {
                match find(&target, piece, end) {
                    Some(place) => end = place + piece.len(),
                    None => found = false,
                }
            }
            if !found {
                break;
            }
        }
        if found {
            return Some(at..end);
        }
        start = at + 1;
    }
    None
}

fn is_upper(c: char) -> bool {
    c.is_ascii_uppercase()
}

fn is_lower(c: char) -> bool {
    c.is_ascii_lowercase()
}

fn is_number(c: char) -> bool {
    c.is_ascii_digit()
}

fn is_alphanumeric(c: char) -> bool {
    is_lower(c) || is_upper(c) || is_number(c)
}

fn is_whitespace(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r')
}

fn is_camel_case_pattern(word: &[char]) -> bool {
    let upper = word.iter().filter(|&&c| is_upper(c)).count();
    let lower = word.iter().filter(|&&c| is_lower(c)).count();
    let whitespace = word.iter().filter(|&&c| is_whitespace(c)).count();
    if (upper == 0 || lower == 0) && whitespace == 0 {
        word.len() <= 30
    } else {
        upper <= 5
    }
}

struct Analysis {
    upper: f64,
    lower: f64,
    alpha: f64,
    numeric: f64,
}

fn analyze(word: &[char]) -> Analysis {
    let share = |test: fn(char) -> bool| {
        word.iter().filter(|&&c| test(c)).count() as f64 / word.len() as f64
    };
    Analysis {
        upper: share(is_upper),
        lower: share(is_lower),
        alpha: share(is_alphanumeric),
        numeric: share(is_number),
    }
}

/// Where the next word of a camel-case name starts, from `start`.
fn next_anchor(word: &[char], start: usize) -> usize {
    (start..word.len())
        .find(|&i| {
            let c = word[i];
            is_upper(c) || is_number(c) || (i > 0 && !is_alphanumeric(word[i - 1]))
        })
        .unwrap_or(word.len())
}

fn join(head: Range<usize>, mut tail: Vec<Range<usize>>) -> Vec<Range<usize>> {
    match tail.first_mut() {
        None => vec![head],
        Some(first) if first.start == head.end => {
            first.start = head.start;
            tail
        }
        Some(_) => {
            tail.insert(0, head);
            tail
        }
    }
}

fn camel_from(word: &[char], target: &[char], i: usize, j: usize) -> Option<Vec<Range<usize>>> {
    if i == word.len() {
        return Some(Vec::new());
    }
    if j == target.len() || word[i] != lower(target[j]) {
        return None;
    }
    let mut result = camel_from(word, target, i + 1, j + 1);
    let mut next = j + 1;
    while result.is_none() {
        next = next_anchor(target, next);
        if next >= target.len() {
            break;
        }
        result = camel_from(word, target, i + 1, next);
        next += 1;
    }
    result.map(|tail| join(j..j + 1, tail))
}

fn matches_camel_case(word: &str, target: &str) -> Option<Vec<Range<usize>>> {
    let trimmed = target.trim();
    if trimmed.is_empty() {
        return None;
    }
    // Ranges count from the start of `target`, as VS Code's do from the trimmed text.
    let word: Vec<char> = word.chars().collect();
    if !is_camel_case_pattern(&word) {
        return None;
    }
    let mut target: Vec<char> = trimmed.chars().take(60).collect();
    let analysis = analyze(&target);
    let camel = analysis.lower > 0.2
        && analysis.upper < 0.8
        && analysis.alpha > 0.6
        && analysis.numeric < 0.2;
    if !camel {
        let upper_case = analysis.lower == 0.0 && analysis.upper > 0.6;
        if !upper_case {
            return None;
        }
        target = target.into_iter().map(lower).collect();
    }
    let word: Vec<char> = word.into_iter().map(lower).collect();
    let mut i = 0;
    while i < target.len() {
        if let Some(result) = camel_from(&word, &target, 0, i) {
            return Some(result);
        }
        i = next_anchor(&target, i + 1);
    }
    None
}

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

    /// One piece that matches.
    fn one(range: Range<usize>) -> Option<Vec<Range<usize>>> {
        Some(Vec::from([range]))
    }

    #[test]
    fn a_word_matches_anywhere_case_ignored() {
        assert_eq!(matches_fuzzy("", "LF"), Some(vec![]));
        assert_eq!(matches_fuzzy("lf", "CRLF"), one(2..4));
        assert_eq!(matches_fuzzy("Script", "TypeScript"), one(4..10));
        assert_eq!(matches_fuzzy("xyz", "TypeScript"), None);
    }

    #[test]
    fn a_star_stands_for_any_text() {
        assert_eq!(matches_fuzzy("t*t", "TypeScript"), one(0..10));
        assert_eq!(matches_fuzzy("type*", "TypeScript"), one(0..10));
        assert_eq!(matches_fuzzy("s*p", "TypeScript"), one(4..9));
    }

    #[test]
    fn camel_case_matches_the_starts_of_words() {
        assert_eq!(matches_fuzzy("ts", "TypeScript"), Some(vec![0..1, 4..5]));
        assert_eq!(
            matches_fuzzy("gtl", "goToLine"),
            Some(vec![0..1, 2..3, 4..5])
        );
        assert_eq!(
            matches_fuzzy("cu", "Convert to UTF"),
            Some(vec![0..1, 11..12])
        );
        assert_eq!(matches_fuzzy("ts", "tests"), one(3..5));
    }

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
