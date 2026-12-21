//! Scoring files, commands and symbols for quick open, as VS Code 1.150.0's
//! `src/vs/base/common/fuzzyScorer.ts` does (MIT, Copyright (c) Microsoft Corporation):
//! `prepareQuery` splits the text at spaces and takes out `*`, `…`, quotes and a trailing `#`;
//! `scoreItemFuzzy` puts a match of the whole path first, then a match at the start of the label,
//! then one in the label, then one in the folder and label together; `compareItemScores` sorts by
//! that and then prefers shorter and more compact matches. The score of one string is nucleo's
//! (`nucleo-matcher`, MPL-2.0), not VS Code's `scoreFuzzy`. The tests are `fuzzyScorer.test.ts`'s
//! for `prepareQuery`, `scoreItem` and `compareFilesByScore`; those for `scoreFuzzy`'s own numbers,
//! its cache and `scoreFuzzy2` are not ported, and two of match scattering are ignored, where
//! nucleo prefers the starts of words to VS Code's runs. Positions count chars (nucleo's graphemes), where
//! VS Code counts UTF-16 units.

use std::cmp::Ordering;
use std::ops::Range;
use std::path::MAIN_SEPARATOR;

use nucleo_matcher::pattern::{Atom, AtomKind, CaseMatching, Normalization};
use nucleo_matcher::{Config, Matcher, Utf32Str};

use crate::compare_anything;

/// `PATH_IDENTITY_SCORE`, `LABEL_PREFIX_SCORE_THRESHOLD`, `LABEL_SCORE_THRESHOLD`.
const PATH_IDENTITY_SCORE: u32 = 1 << 18;
const LABEL_PREFIX_SCORE_THRESHOLD: u32 = 1 << 17;
const LABEL_SCORE_THRESHOLD: u32 = 1 << 16;

/// A piece of the query between spaces: `IPreparedQueryPiece`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct QueryPiece {
    pub original: String,
    pub original_lowercase: String,
    /// With this system's path separator.
    pub path_normalized: String,
    /// Without spaces, `*`, `…`, quotes and a trailing `#`.
    pub normalized: String,
    pub normalized_lowercase: String,
    /// In quotes: no fuzzy matching.
    pub expect_contiguous_match: bool,
}

/// `IPreparedQuery`: the whole text, and its pieces when it has more than one.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PreparedQuery {
    pub original: String,
    pub original_lowercase: String,
    pub path_normalized: String,
    pub normalized: String,
    pub normalized_lowercase: String,
    pub expect_contiguous_match: bool,
    pub values: Option<Vec<QueryPiece>>,
    pub contains_path_separator: bool,
}

impl PreparedQuery {
    fn piece(&self) -> QueryPiece {
        QueryPiece {
            original: self.original.clone(),
            original_lowercase: self.original_lowercase.clone(),
            path_normalized: self.path_normalized.clone(),
            normalized: self.normalized.clone(),
            normalized_lowercase: self.normalized_lowercase.clone(),
            expect_contiguous_match: self.expect_contiguous_match,
        }
    }
}

fn expects_exact_match(query: &str) -> bool {
    query.len() >= 2 && query.starts_with('"') && query.ends_with('"')
}

/// `normalizeQuery`: the path and the text to match.
fn normalize_query(original: &str) -> (String, String, String) {
    let path_normalized = if MAIN_SEPARATOR == '\\' {
        original.replace('/', "\\")
    } else {
        original.replace('\\', "/")
    };
    let mut normalized: String = path_normalized
        .chars()
        .filter(|&c| c != '*' && c != '\u{2026}' && c != '"' && !c.is_whitespace())
        .collect();
    // A trailing `#`, not one alone (`(?<=.)#$`).
    if normalized.len() > 1 && normalized.ends_with('#') {
        normalized.pop();
    }
    let lowercase = normalized.to_lowercase();
    (path_normalized, normalized, lowercase)
}

/// `prepareQuery`.
pub fn prepare_query(original: &str) -> PreparedQuery {
    let (path_normalized, normalized, normalized_lowercase) = normalize_query(original);
    let pieces: Vec<&str> = original.split(' ').collect();
    let values = (pieces.len() > 1)
        .then(|| {
            pieces
                .iter()
                .filter_map(|piece| {
                    let (path_normalized, normalized, normalized_lowercase) =
                        normalize_query(piece);
                    (!normalized.is_empty()).then(|| QueryPiece {
                        original: (*piece).to_owned(),
                        original_lowercase: piece.to_lowercase(),
                        path_normalized,
                        normalized,
                        normalized_lowercase,
                        expect_contiguous_match: expects_exact_match(piece),
                    })
                })
                .collect::<Vec<_>>()
        })
        .filter(|values| !values.is_empty());
    PreparedQuery {
        original: original.to_owned(),
        original_lowercase: original.to_lowercase(),
        contains_path_separator: path_normalized.contains(MAIN_SEPARATOR),
        path_normalized,
        normalized,
        normalized_lowercase,
        expect_contiguous_match: expects_exact_match(original),
        values,
    }
}

/// What is scored: `IItemAccessor`'s label, description and path. A file's description is its
/// folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Item<'a> {
    pub label: &'a str,
    pub description: Option<&'a str>,
    pub path: Option<&'a str>,
}

/// `IItemScore`: 0 for no match, and where the label and the description match, in chars.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ItemScore {
    pub score: u32,
    pub label_match: Vec<Range<usize>>,
    pub description_match: Vec<Range<usize>>,
}

/// Scores with one nucleo matcher, which keeps its memory between items. One per thread.
pub struct Scorer {
    matcher: Matcher,
    chars: Vec<char>,
    indices: Vec<u32>,
}

impl Default for Scorer {
    fn default() -> Self {
        Self::new()
    }
}

impl Scorer {
    pub fn new() -> Self {
        Self {
            matcher: Matcher::new(Config::DEFAULT.match_paths()),
            chars: Vec::new(),
            indices: Vec::new(),
        }
    }

    /// `scoreFuzzy`: nucleo's score of the query in the target, case ignored, and the chars it
    /// matches. In order but with gaps, or as one piece when `contiguous`.
    pub fn score_fuzzy(
        &mut self,
        target: &str,
        query: &str,
        contiguous: bool,
    ) -> Option<(u32, Vec<usize>)> {
        if target.is_empty() || query.is_empty() {
            return None;
        }
        let kind = if contiguous {
            AtomKind::Substring
        } else {
            AtomKind::Fuzzy
        };
        let atom = Atom::new(
            query,
            CaseMatching::Ignore,
            Normalization::Smart,
            kind,
            false,
        );
        self.indices.clear();
        let haystack = Utf32Str::new(target, &mut self.chars);
        let score = atom.indices(haystack, &mut self.matcher, &mut self.indices)?;
        let mut indices: Vec<usize> = self.indices.iter().map(|&at| at as usize).collect();
        indices.sort_unstable();
        indices.dedup();
        // `computeCharScore`'s same case bonus, which nucleo, ignoring case, does not give.
        let target: Vec<char> = target.chars().collect();
        let same_case = indices
            .iter()
            .zip(query.chars())
            .filter(|&(&at, c)| target.get(at) == Some(&c))
            .count() as u32;
        Some((u32::from(score).max(1) + same_case, indices))
    }

    /// `scoreItemFuzzy`. `allow_non_contiguous`: gaps are allowed unless the query is in quotes.
    pub fn score_item(
        &mut self,
        item: &Item,
        query: &PreparedQuery,
        allow_non_contiguous: bool,
    ) -> ItemScore {
        if query.normalized.is_empty() || item.label.is_empty() {
            return ItemScore::default();
        }
        let prefer_label = item.path.is_none() || !query.contains_path_separator;
        // A match of the whole path comes first.
        if let Some(path) = item.path {
            let same = if cfg!(target_os = "linux") {
                query.path_normalized == path
            } else {
                query.path_normalized.to_lowercase() == path.to_lowercase()
            };
            if same {
                return ItemScore {
                    score: PATH_IDENTITY_SCORE,
                    label_match: std::iter::once(0..item.label.chars().count()).collect(),
                    description_match: item
                        .description
                        .map(|description| {
                            std::iter::once(0..description.chars().count()).collect()
                        })
                        .unwrap_or_default(),
                };
            }
        }
        match &query.values {
            Some(values) if values.len() > 1 => {
                let mut total = ItemScore::default();
                for piece in values {
                    let score =
                        self.score_item_piece(item, piece, prefer_label, allow_non_contiguous);
                    if score.score == 0 {
                        // Every piece has to match.
                        return ItemScore::default();
                    }
                    total.score += score.score;
                    total.label_match.extend(score.label_match);
                    total.description_match.extend(score.description_match);
                }
                total.label_match = normalize_matches(total.label_match);
                total.description_match = normalize_matches(total.description_match);
                total
            }
            _ => self.score_item_piece(item, &query.piece(), prefer_label, allow_non_contiguous),
        }
    }

    /// `doScoreItemFuzzySingle`.
    fn score_item_piece(
        &mut self,
        item: &Item,
        query: &QueryPiece,
        prefer_label: bool,
        allow_non_contiguous: bool,
    ) -> ItemScore {
        let contiguous = !allow_non_contiguous || query.expect_contiguous_match;
        if (prefer_label || item.description.is_none())
            && let Some((score, positions)) =
                self.score_fuzzy(item.label, &query.normalized, contiguous)
        {
            let label_length = item.label.chars().count();
            let query_length = query.normalized.chars().count();
            let prefix = item
                .label
                .to_lowercase()
                .starts_with(&query.normalized_lowercase);
            // A match at the start of the label goes first, a short label before a long one.
            let (base, label_match) = if prefix {
                let boost = ((query_length as f64 / label_length as f64) * 100.0).round() as u32;
                (
                    LABEL_PREFIX_SCORE_THRESHOLD + boost,
                    std::iter::once(0..query_length).collect(),
                )
            } else {
                (LABEL_SCORE_THRESHOLD, create_matches(&positions))
            };
            return ItemScore {
                score: base + score,
                label_match,
                description_match: Vec::new(),
            };
        }
        let Some(description) = item.description else {
            return ItemScore::default();
        };
        // A file's folder ends with a separator before its name.
        let prefix = if item.path.is_some() {
            format!("{description}{MAIN_SEPARATOR}")
        } else {
            description.to_owned()
        };
        let prefix_length = prefix.chars().count();
        let target = format!("{prefix}{}", item.label);
        let Some((score, positions)) = self.score_fuzzy(&target, &query.normalized, contiguous)
        else {
            return ItemScore::default();
        };
        let mut label_match = Vec::new();
        let mut description_match = Vec::new();
        for range in create_matches(&positions) {
            if range.start < prefix_length && range.end > prefix_length {
                label_match.push(0..range.end - prefix_length);
                description_match.push(range.start..prefix_length);
            } else if range.start >= prefix_length {
                label_match.push(range.start - prefix_length..range.end - prefix_length);
            } else {
                description_match.push(range);
            }
        }
        ItemScore {
            score,
            label_match,
            description_match,
        }
    }
}

/// `createMatches`: positions next to each other make one range.
fn create_matches(positions: &[usize]) -> Vec<Range<usize>> {
    let mut ranges: Vec<Range<usize>> = Vec::new();
    for &at in positions {
        match ranges.last_mut() {
            Some(last) if last.end == at => last.end += 1,
            _ => ranges.push(at..at + 1),
        }
    }
    ranges
}

/// `normalizeMatches`: sorted, with ranges that touch or overlap joined.
fn normalize_matches(mut ranges: Vec<Range<usize>>) -> Vec<Range<usize>> {
    ranges.sort_by_key(|range| range.start);
    let mut joined: Vec<Range<usize>> = Vec::new();
    for range in ranges {
        match joined.last_mut() {
            Some(last) if range.start <= last.end && last.start <= range.end => {
                last.start = last.start.min(range.start);
                last.end = last.end.max(range.end);
            }
            _ => joined.push(range),
        }
    }
    joined
}

/// `compareItemScores`: which of two scored items comes first.
pub fn compare_item_scores(
    a: &Item,
    b: &Item,
    score_a: &ItemScore,
    score_b: &ItemScore,
    query: &PreparedQuery,
) -> Ordering {
    let (sa, sb) = (score_a.score, score_b.score);
    // 1. A match of the whole path.
    if (sa == PATH_IDENTITY_SCORE || sb == PATH_IDENTITY_SCORE) && sa != sb {
        return if sa == PATH_IDENTITY_SCORE {
            Ordering::Less
        } else {
            Ordering::Greater
        };
    }
    // 2. A match in the label before one in the folder and label.
    if sa > LABEL_SCORE_THRESHOLD || sb > LABEL_SCORE_THRESHOLD {
        if sa != sb {
            return sb.cmp(&sa);
        }
        if sa < LABEL_PREFIX_SCORE_THRESHOLD && sb < LABEL_PREFIX_SCORE_THRESHOLD {
            let by_length = compare_by_match_length(&score_a.label_match, &score_b.label_match);
            if by_length != Ordering::Equal {
                return by_length;
            }
        }
        let (la, lb) = (a.label.chars().count(), b.label.chars().count());
        if la != lb {
            return la.cmp(&lb);
        }
    }
    // 3. The score.
    if sa != sb {
        return sb.cmp(&sa);
    }
    // 4. A match in the label.
    match (
        score_a.label_match.is_empty(),
        score_b.label_match.is_empty(),
    ) {
        (false, true) => return Ordering::Less,
        (true, false) => return Ordering::Greater,
        _ => {}
    }
    // 5. The more compact match.
    let (da, db) = (match_distance(a, score_a), match_distance(b, score_b));
    if da != 0 && db != 0 && da != db {
        return da.cmp(&db);
    }
    // 6. The rest.
    fallback_compare(a, b, query)
}

/// `computeLabelAndDescriptionMatchDistance`.
fn match_distance(item: &Item, score: &ItemScore) -> i64 {
    let start = score
        .description_match
        .first()
        .or_else(|| score.label_match.first())
        .map_or(-1, |range| range.start as i64);
    let end = if let Some(last) = score.label_match.last() {
        let mut end = last.end as i64;
        if !score.description_match.is_empty()
            && let Some(description) = item.description
        {
            end += description.chars().count() as i64;
        }
        end
    } else {
        score
            .description_match
            .last()
            .map_or(-1, |range| range.end as i64)
    };
    end - start
}

/// `compareByMatchLength`: the shorter span of matches first.
fn compare_by_match_length(a: &[Range<usize>], b: &[Range<usize>]) -> Ordering {
    match (a.is_empty(), b.is_empty()) {
        (true, true) => return Ordering::Equal,
        (false, true) => return Ordering::Less,
        (true, false) => return Ordering::Greater,
        _ => {}
    }
    let length = |ranges: &[Range<usize>]| ranges[ranges.len() - 1].end - ranges[0].start;
    length(a).cmp(&length(b))
}

/// `fallbackCompare`: the shorter label and description, then the shorter path, then by name.
fn fallback_compare(a: &Item, b: &Item, query: &PreparedQuery) -> Ordering {
    let length = |item: &Item| {
        item.label.chars().count() + item.description.map_or(0, |d| d.chars().count())
    };
    if length(a) != length(b) {
        return length(a).cmp(&length(b));
    }
    if let (Some(pa), Some(pb)) = (a.path, b.path)
        && pa.chars().count() != pb.chars().count()
    {
        return pa.chars().count().cmp(&pb.chars().count());
    }
    if a.label != b.label {
        return compare_anything(a.label, b.label, &query.normalized);
    }
    if let (Some(da), Some(db)) = (a.description, b.description)
        && da != db
    {
        return compare_anything(da, db, &query.normalized);
    }
    if let (Some(pa), Some(pb)) = (a.path, b.path)
        && pa != pb
    {
        return compare_anything(pa, pb, &query.normalized);
    }
    Ordering::Equal
}

#[cfg(test)]
mod tests {
    use std::cmp::Ordering;
    use std::path::MAIN_SEPARATOR;

    use super::*;

    /// `URI.file(path).fsPath`: from the root, with this system's separator.
    fn path(file: &str) -> String {
        let file = file.replace(['/', '\\'], std::path::MAIN_SEPARATOR_STR);
        if file.starts_with(MAIN_SEPARATOR) {
            file
        } else {
            format!("{MAIN_SEPARATOR}{file}")
        }
    }

    /// `ResourceAccessor.getItemLabel`: the file's name.
    fn label(file: &str) -> String {
        let path = path(file);
        path.rsplit(MAIN_SEPARATOR).next().unwrap_or("").to_owned()
    }

    /// `ResourceAccessor`: the name, the folder and the whole path.
    fn parts(file: &str) -> (String, String, String) {
        let path = path(file);
        let (folder, name) = path.rsplit_once(MAIN_SEPARATOR).unwrap();
        let folder = if folder.is_empty() {
            MAIN_SEPARATOR.to_string()
        } else {
            folder.to_owned()
        };
        (name.to_owned(), folder, path)
    }

    fn score(file: &str, query: &str) -> ItemScore {
        let (label, description, path) = parts(file);
        let item = Item {
            label: &label,
            description: Some(&description),
            path: Some(&path),
        };
        Scorer::new().score_item(&item, &prepare_query(query), true)
    }

    fn ranges(ranges: &[(usize, usize)]) -> Vec<Range<usize>> {
        ranges.iter().map(|&(start, end)| start..end).collect()
    }

    /// Sorts the files given in this order by the query, as `compareItemsByFuzzyScore`, and checks
    /// that the first ones are those expected.
    fn assert_sorted(files: &[&str], order: &[usize], query: &str, expected: &[usize]) {
        let query = prepare_query(query);
        let mut scorer = Scorer::new();
        let parts: Vec<_> = files.iter().map(|file| parts(file)).collect();
        let items: Vec<Item> = parts
            .iter()
            .map(|(label, description, path)| Item {
                label,
                description: Some(description),
                path: Some(path),
            })
            .collect();
        let scores: Vec<ItemScore> = items
            .iter()
            .map(|item| scorer.score_item(item, &query, true))
            .collect();
        let mut sorted = order.to_vec();
        sorted.sort_by(|&a, &b| {
            compare_item_scores(&items[a], &items[b], &scores[a], &scores[b], &query)
        });
        assert_eq!(
            &sorted[..expected.len()],
            expected,
            "{:?} sorted for {:?}",
            order.iter().map(|&i| files[i]).collect::<Vec<_>>(),
            query.original
        );
    }

    #[test]
    fn prepare_query_normalizes() {
        assert_eq!(prepare_query(" f*a ").normalized, "fa");
        assert_eq!(prepare_query(" f\u{2026}a ").normalized, "fa");
        assert_eq!(prepare_query("main#").normalized, "main");
        assert_eq!(prepare_query("main#").original, "main#");
        assert_eq!(prepare_query("foo*").normalized, "foo");
        assert_eq!(prepare_query("foo*").original, "foo*");
        let query = prepare_query("model Tester.ts");
        assert_eq!(query.original, "model Tester.ts");
        assert_eq!(query.original_lowercase, "model tester.ts");
        assert_eq!(query.normalized, "modelTester.ts");
        assert!(!query.expect_contiguous_match);
        assert_eq!(
            prepare_query("Model Tester.ts").normalized_lowercase,
            "modeltester.ts"
        );
        assert!(!prepare_query("ModelTester.ts").contains_path_separator);
        assert!(prepare_query(&format!("Model{MAIN_SEPARATOR}Tester.ts")).contains_path_separator);
        assert!(prepare_query("\"hello\"").expect_contiguous_match);
        assert_eq!(prepare_query("\"hello\"").normalized, "hello");
        // `#` is kept at the start and alone.
        assert_eq!(
            prepare_query("#SpecialFunction").normalized,
            "#SpecialFunction"
        );
        assert_eq!(prepare_query("#").normalized, "#");
        assert_eq!(prepare_query("MyClass#*").normalized, "MyClass");
    }

    #[test]
    fn prepare_query_splits_at_spaces() {
        let query = prepare_query("He*llo World");
        assert_eq!(query.original, "He*llo World");
        assert_eq!(query.normalized, "HelloWorld");
        assert_eq!(query.normalized_lowercase, "helloworld");
        let values = query.values.as_ref().unwrap();
        assert_eq!(values.len(), 2);
        assert_eq!(values[0].original, "He*llo");
        assert_eq!(values[0].normalized, "Hello");
        assert_eq!(values[0].normalized_lowercase, "hello");
        assert_eq!(values[1].original, "World");
        assert_eq!(values[1].normalized, "World");

        let query = prepare_query(" Hello   World  \t");
        assert_eq!(query.original, " Hello   World  \t");
        assert_eq!(query.original_lowercase, " hello   world  \t");
        assert_eq!(query.normalized, "HelloWorld");
        let values = query.values.as_ref().unwrap();
        assert_eq!(values.len(), 2);
        assert_eq!(values[0].original, "Hello");
        assert_eq!(values[1].original, "World");
    }

    #[cfg(windows)]
    #[test]
    fn prepare_query_uses_backslashes_on_windows() {
        for query in ["C:\\some\\path", "C:/some/path"] {
            let query = prepare_query(query);
            assert_eq!(query.path_normalized, "C:\\some\\path");
            assert_eq!(query.normalized, "C:\\some\\path");
            assert!(query.contains_path_separator);
        }
    }

    #[cfg(not(windows))]
    #[test]
    fn prepare_query_uses_slashes_elsewhere() {
        for query in ["/some/path", "\\some\\path"] {
            let query = prepare_query(query);
            assert_eq!(query.path_normalized, "/some/path");
            assert_eq!(query.normalized, "/some/path");
            assert!(query.contains_path_separator);
        }
    }

    /// `scoreItem - matches are proper`
    #[test]
    fn score_item_matches_are_proper() {
        let file = "/xyz/some/path/someFile123.txt";
        let (label, description, full) = parts(file);
        let nothing = Item {
            label: "",
            description: None,
            path: None,
        };
        assert_eq!(
            Scorer::new()
                .score_item(&nothing, &prepare_query("something"), true)
                .score,
            0
        );

        let identity = score(file, &full);
        assert!(identity.score > 0);
        assert_eq!(
            identity.description_match,
            ranges(&[(0, description.len())])
        );
        assert_eq!(identity.label_match, ranges(&[(0, label.len())]));

        let prefix = score(file, "som");
        assert!(prefix.score > 0);
        assert!(prefix.description_match.is_empty());
        assert_eq!(prefix.label_match, ranges(&[(0, 3)]));

        let camel_case = score(file, "sF");
        assert!(camel_case.score > 0);
        assert!(camel_case.description_match.is_empty());
        assert_eq!(camel_case.label_match, ranges(&[(0, 1), (4, 5)]));

        let in_name = score(file, "of");
        assert!(in_name.score > 0);
        assert!(in_name.description_match.is_empty());
        assert_eq!(in_name.label_match, ranges(&[(1, 2), (4, 5)]));

        let in_path = score(file, "xyz123");
        assert!(in_path.score > 0);
        assert_eq!(in_path.label_match, ranges(&[(8, 11)]));
        assert_eq!(in_path.description_match, ranges(&[(1, 4)]));

        let ellipsis = score(file, "\u{2026}me/path/someFile123.txt");
        assert!(ellipsis.score > 0);

        let none = score(file, "987");
        assert_eq!(none.score, 0);
        assert!(none.label_match.is_empty());
        assert!(none.description_match.is_empty());

        let not_exact = score(file, "\"sF\"");
        assert_eq!(not_exact.score, 0);

        assert!(identity.score > prefix.score);
        assert!(prefix.score > in_name.score);
        assert!(in_name.score > in_path.score);
    }

    /// `scoreItem - multiple`
    #[test]
    fn score_item_multiple() {
        let file = "/xyz/some/path/someFile123.txt";
        let one = score(file, "xyz some");
        assert!(one.score > 0);
        assert_eq!(one.label_match, ranges(&[(0, 4)]));
        assert_eq!(one.description_match, ranges(&[(1, 4)]));

        let two = score(file, "some xyz");
        assert_eq!(one.score, two.score);
        assert_eq!(two.label_match, ranges(&[(0, 4)]));
        assert_eq!(two.description_match, ranges(&[(1, 4)]));

        let three = score(file, "some xyz file file123");
        assert!(three.score > two.score);
        assert_eq!(three.label_match, ranges(&[(0, 11)]));
        assert_eq!(three.description_match, ranges(&[(1, 4)]));

        let four = score(file, "path z y");
        assert!(four.score > 0);
        assert!(four.score < two.score);
        assert!(four.label_match.is_empty());
        assert_eq!(four.description_match, ranges(&[(2, 4), (10, 14)]));
    }

    /// `scoreItem - multiple with cache yields different results`: quotes make another query.
    #[test]
    fn score_item_quotes_in_one_piece() {
        let file = "/xyz/some/path/someFile123.txt";
        assert!(score(file, "xyz sm").score > 0);
        assert_eq!(score(file, "xyz \"sm\"").score, 0);
    }

    /// `scoreItem - invalid input`
    #[test]
    fn score_item_invalid_input() {
        assert_eq!(score("/a/b.txt", "").score, 0);
        let nothing = Item {
            label: "",
            description: None,
            path: None,
        };
        assert_eq!(
            Scorer::new()
                .score_item(&nothing, &prepare_query("null"), true)
                .score,
            0
        );
    }

    /// `scoreItem - optimize for file paths`
    #[test]
    fn score_item_optimizes_for_file_paths() {
        let result = score("/xyz/others/spath/some/xsp/file123.txt", "xspfile123");
        assert!(result.score > 0);
        assert_eq!(result.label_match, ranges(&[(0, 7)]));
        assert_eq!(result.description_match, ranges(&[(23, 26)]));
    }

    /// `scoreItem - avoid match scattering (bug #36119)`
    #[test]
    fn score_item_avoids_match_scattering() {
        let result = score("projects/ui/cula/ats/target.mk", "tcltarget.mk");
        assert!(result.score > 0);
        assert!(!result.description_match.is_empty());
        assert_eq!(result.label_match, ranges(&[(0, 9)]));
    }

    /// `scoreItem - prefers more compact matches`
    #[test]
    fn score_item_prefers_more_compact_matches() {
        let result = score("/1a111d1/11a1d1/something.txt", "ad");
        assert!(result.score > 0);
        assert!(result.label_match.is_empty());
        assert_eq!(result.description_match, ranges(&[(11, 12), (13, 14)]));
    }

    /// `scoreItem - proper target offset` and `#2`
    #[test]
    fn score_item_proper_target_offset() {
        assert_eq!(score("etem", "teem").score, 0);
        assert_eq!(score("ede", "de").label_match, ranges(&[(1, 3)]));
    }

    /// `scoreItem - no match unless query contained in sequence`
    #[test]
    fn score_item_needs_the_query_in_sequence() {
        assert_eq!(score("abcde", "edcda").score, 0);
    }

    /// `scoreItem - match if using slash or backslash`
    #[test]
    fn score_item_matches_slash_or_backslash() {
        for query in ["abcde\\super\\duper", "abcde/super/duper"] {
            assert!(score("abcde/super/duper", query).score > 0, "{query}");
        }
    }

    /// `scoreItem - ensure upper case bonus only applies on non-consecutive matches (bug #134723)`
    #[test]
    fn score_item_upper_case_bonus_not_for_consecutive_matches() {
        assert!(score("asdfasdfasdf", "asdf").score > score("ASDFasdfasdf", "asdf").score);
    }

    /// `Using quotes should expect contiguous matches match` and `... highlight contiguous indexes`
    #[test]
    fn quotes_expect_contiguous_matches() {
        assert_eq!(score("contiguous", "\"contguous\"").score, 0);
        assert!(score("contiguous", "\"contiguous\"").score > 0);
        assert_eq!(
            score("2021-7-26.md", "\"26\"").label_match,
            ranges(&[(7, 9)])
        );
    }

    /// `Workspace symbol search with special characters (#, *)`
    #[test]
    fn symbols_with_special_characters() {
        let mut scorer = Scorer::new();
        for (target, query) in [
            ("main", "main#"),
            ("foo", "foo*"),
            ("MyClass", "MyClass#*"),
            ("MyClass", "MC#"),
            ("#SpecialFunction", "#SpecialFunction"),
            ("#", "#"),
        ] {
            let item = Item {
                label: target,
                description: None,
                path: None,
            };
            let result = scorer.score_item(&item, &prepare_query(query), true);
            assert!(result.score > 0, "{query} in {target}");
            assert!(!result.label_match.is_empty());
        }
    }

    #[test]
    fn without_a_query_the_shorter_comes_first() {
        let query = prepare_query("");
        let a = Item {
            label: "b.txt",
            description: Some("src"),
            path: None,
        };
        let b = Item {
            label: "a.txt",
            description: Some("src/long"),
            path: None,
        };
        let none = ItemScore::default();
        assert_eq!(
            compare_item_scores(&a, &b, &none, &none, &query),
            Ordering::Less
        );
    }

    /// `compareItemsByScore - identity`
    #[test]
    fn identity() {
        let files = [
            "/some/path/fileA.txt",
            "/some/path/other/fileB.txt",
            "/unrelated/some/path/other/fileC.txt",
        ];
        assert_sorted(&files, &[0, 1, 2], &path(files[0]), &[0, 1, 2]);
        assert_sorted(&files, &[2, 1, 0], &path(files[0]), &[0, 1, 2]);
        assert_sorted(&files, &[0, 1, 2], &path(files[1]), &[1, 0, 2]);
        assert_sorted(&files, &[2, 1, 0], &path(files[1]), &[1, 0, 2]);
    }

    /// `compareFilesByScore - basename prefix`
    #[test]
    fn basename_prefix() {
        let files = [
            "/some/path/fileA.txt",
            "/some/path/other/fileB.txt",
            "/unrelated/some/path/other/fileC.txt",
        ];
        assert_sorted(&files, &[0, 1, 2], &label(files[0]), &[0, 1, 2]);
        assert_sorted(&files, &[2, 1, 0], &label(files[0]), &[0, 1, 2]);
        assert_sorted(&files, &[0, 1, 2], &label(files[1]), &[1, 0, 2]);
        assert_sorted(&files, &[2, 1, 0], &label(files[1]), &[1, 0, 2]);
    }

    /// `compareFilesByScore - basename camelcase`
    #[test]
    fn basename_camelcase() {
        let files = [
            "/some/path/fileA.txt",
            "/some/path/other/fileB.txt",
            "/unrelated/some/path/other/fileC.txt",
        ];
        assert_sorted(&files, &[0, 1, 2], "fA", &[0, 1, 2]);
        assert_sorted(&files, &[2, 1, 0], "fA", &[0, 1, 2]);
        assert_sorted(&files, &[0, 1, 2], "fB", &[1, 0, 2]);
        assert_sorted(&files, &[2, 1, 0], "fB", &[1, 0, 2]);
    }

    /// `compareFilesByScore - basename scores`
    #[test]
    fn basename_scores() {
        let files = [
            "/some/path/fileA.txt",
            "/some/path/other/fileB.txt",
            "/unrelated/some/path/other/fileC.txt",
        ];
        assert_sorted(&files, &[0, 1, 2], "fileA", &[0, 1, 2]);
        assert_sorted(&files, &[2, 1, 0], "fileA", &[0, 1, 2]);
        assert_sorted(&files, &[0, 1, 2], "fileB", &[1, 0, 2]);
        assert_sorted(&files, &[2, 1, 0], "fileB", &[1, 0, 2]);
    }

    /// `compareFilesByScore - path scores`
    #[test]
    fn path_scores() {
        let files = [
            "/some/path/fileA.txt",
            "/some/path/other/fileB.txt",
            "/unrelated/some/path/other/fileC.txt",
        ];
        assert_sorted(&files, &[0, 1, 2], "pathfileA", &[0, 1, 2]);
        assert_sorted(&files, &[2, 1, 0], "pathfileA", &[0, 1, 2]);
        assert_sorted(&files, &[0, 1, 2], "pathfileB", &[1, 0, 2]);
        assert_sorted(&files, &[2, 1, 0], "pathfileB", &[1, 0, 2]);
    }

    /// `compareFilesByScore - prefer shorter basenames`
    #[test]
    fn prefer_shorter_basenames() {
        let files = [
            "/some/path/fileA.txt",
            "/some/path/other/fileBLonger.txt",
            "/unrelated/the/path/other/fileC.txt",
        ];
        assert_sorted(&files, &[0, 1, 2], "somepath", &[0, 1, 2]);
        assert_sorted(&files, &[2, 1, 0], "somepath", &[0, 1, 2]);
    }

    /// `compareFilesByScore - prefer shorter basenames (match on basename)`
    #[test]
    fn prefer_shorter_basenames_match_on_basename() {
        let files = [
            "/some/path/fileA.txt",
            "/some/path/other/fileBLonger.txt",
            "/unrelated/the/path/other/fileC.txt",
        ];
        assert_sorted(&files, &[0, 1, 2], "file", &[0, 2, 1]);
        assert_sorted(&files, &[2, 1, 0], "file", &[0, 2, 1]);
    }

    /// `compareFilesByScore - prefer shorter paths`
    #[test]
    fn prefer_shorter_paths() {
        let files = [
            "/some/path/fileA.txt",
            "/some/path/other/fileB.txt",
            "/unrelated/some/path/other/fileC.txt",
        ];
        assert_sorted(&files, &[0, 1, 2], "somepath", &[0, 1, 2]);
        assert_sorted(&files, &[2, 1, 0], "somepath", &[0, 1, 2]);
    }

    /// `compareFilesByScore - prefer shorter paths (bug #17443)`
    #[test]
    fn prefer_shorter_paths_bug_17443() {
        let files = ["config/test/t1.js", "config/test.js", "config/test/t2.js"];
        assert_sorted(&files, &[0, 1, 2], "co/te", &[1, 0, 2]);
    }

    /// `compareFilesByScore - prefer matches in label over description if scores are otherwise equal`
    #[test]
    fn prefer_matches_in_label_over_description_if_scores_are_otherwise_equal() {
        let files = [
            "parts/quick/arrow-left-dark.svg",
            "parts/quickopen/quickopen.ts",
        ];
        assert_sorted(&files, &[0, 1], "partsquick", &[1, 0]);
    }

    /// `compareFilesByScore - prefer camel case matches`
    #[test]
    fn prefer_camel_case_matches() {
        let files = [
            "config/test/NullPointerException.java",
            "config/test/nopointerexception.java",
        ];
        assert_sorted(&files, &[0, 1], "npe", &[0, 1]);
        assert_sorted(&files, &[0, 1], "NPE", &[0, 1]);
        assert_sorted(&files, &[1, 0], "npe", &[0, 1]);
        assert_sorted(&files, &[1, 0], "NPE", &[0, 1]);
    }

    /// `compareFilesByScore - prefer more compact camel case matches`
    #[test]
    fn prefer_more_compact_camel_case_matches() {
        let files = [
            "config/test/openthisAnythingHandler.js",
            "config/test/openthisisnotsorelevantforthequeryAnyHand.js",
        ];
        assert_sorted(&files, &[0, 1], "AH", &[1, 0]);
        assert_sorted(&files, &[1, 0], "AH", &[1, 0]);
    }

    /// `compareFilesByScore - prefer more compact matches (label)`
    #[test]
    fn prefer_more_compact_matches_label() {
        let files = [
            "config/test/examasdaple.js",
            "config/test/exampleasdaasd.ts",
        ];
        assert_sorted(&files, &[0, 1], "xp", &[1, 0]);
        assert_sorted(&files, &[1, 0], "xp", &[1, 0]);
    }

    /// `compareFilesByScore - prefer more compact matches (path)`
    #[test]
    fn prefer_more_compact_matches_path() {
        let files = [
            "config/test/examasdaple/file.js",
            "config/test/exampleasdaasd/file.ts",
        ];
        assert_sorted(&files, &[0, 1], "xp", &[1, 0]);
        assert_sorted(&files, &[1, 0], "xp", &[1, 0]);
    }

    /// `compareFilesByScore - prefer more compact matches (label and path)`
    #[test]
    fn prefer_more_compact_matches_label_and_path() {
        let files = [
            "config/example/thisfile.ts",
            "config/24234243244/example/file.js",
        ];
        assert_sorted(&files, &[0, 1], "exfile", &[1, 0]);
        assert_sorted(&files, &[1, 0], "exfile", &[1, 0]);
    }

    /// `compareFilesByScore - avoid match scattering (bug #34210)`
    #[test]
    fn avoid_match_scattering_bug_34210() {
        let files = [
            "node_modules1/bundle/lib/model/modules/ot1/index.js",
            "node_modules1/bundle/lib/model/modules/un1/index.js",
            "node_modules1/bundle/lib/model/modules/modu1/index.js",
            "node_modules1/bundle/lib/model/modules/oddl1/index.js",
        ];
        assert_sorted(&files, &[0, 1, 2, 3], "modu1\\index.js", &[2]);
        assert_sorted(&files, &[2, 1, 0, 3], "modu1\\index.js", &[2]);
        assert_sorted(&files, &[0, 1, 2, 3], "un1\\index.js", &[1]);
        assert_sorted(&files, &[2, 1, 0, 3], "un1\\index.js", &[1]);
    }

    /// `compareFilesByScore - avoid match scattering (bug #21019 1.)`
    #[test]
    fn avoid_match_scattering_bug_21019_1() {
        let files = [
            "app/containers/Services/NetworkData/ServiceDetails/ServiceLoad/index.js",
            "app/containers/Services/NetworkData/ServiceDetails/ServiceDistribution/index.js",
            "app/containers/Services/NetworkData/ServiceDetailTabs/ServiceTabs/StatVideo/index.js",
        ];
        assert_sorted(&files, &[0, 1, 2], "StatVideoindex", &[2]);
        assert_sorted(&files, &[2, 1, 0], "StatVideoindex", &[2]);
    }

    /// `compareFilesByScore - avoid match scattering (bug #21019 2.)`
    #[test]
    fn avoid_match_scattering_bug_21019_2() {
        let files = [
            "src/build-helper/store/redux.ts",
            "src/repository/store/redux.ts",
        ];
        assert_sorted(&files, &[0, 1], "reproreduxts", &[1]);
        assert_sorted(&files, &[1, 0], "reproreduxts", &[1]);
    }

    /// `compareFilesByScore - avoid match scattering (bug #26649)`
    #[test]
    fn avoid_match_scattering_bug_26649() {
        let files = [
            "photobook/src/components/AddPagesButton/index.js",
            "photobook/src/components/ApprovalPageHeader/index.js",
            "photobook/src/canvasComponents/BookPage/index.js",
        ];
        assert_sorted(&files, &[0, 1, 2], "bookpageIndex", &[2]);
        assert_sorted(&files, &[2, 1, 0], "bookpageIndex", &[2]);
    }

    /// `compareFilesByScore - avoid match scattering (bug #33247)`
    #[test]
    fn avoid_match_scattering_bug_33247() {
        let files = ["ui/src/utils/constants.js", "ui/src/ui/Icons/index.js"];
        assert_sorted(&files, &[0, 1], "ui\\icons", &[1]);
        assert_sorted(&files, &[1, 0], "ui\\icons", &[1]);
    }

    /// `compareFilesByScore - avoid match scattering (bug #33247 comment)`
    #[test]
    fn avoid_match_scattering_bug_33247_comment() {
        let files = [
            "ui/src/components/IDInput/index.js",
            "ui/src/ui/Input/index.js",
        ];
        assert_sorted(&files, &[0, 1], "ui\\input\\index", &[1]);
        assert_sorted(&files, &[1, 0], "ui\\input\\index", &[1]);
    }

    /// `compareFilesByScore - avoid match scattering (bug #36166)`
    #[test]
    fn avoid_match_scattering_bug_36166() {
        let files = [
            "django/contrib/sites/locale/ga/LC_MESSAGES/django.mo",
            "django/core/signals.py",
        ];
        assert_sorted(&files, &[0, 1], "djancosig", &[1]);
        assert_sorted(&files, &[1, 0], "djancosig", &[1]);
    }

    /// `compareFilesByScore - avoid match scattering (bug #32918)`
    #[test]
    fn avoid_match_scattering_bug_32918() {
        let files = [
            "adsys/protected/config.php",
            "adsys/protected/framework/smarty/sysplugins/smarty_internal_config.php",
            "duowanVideo/wap/protected/config.php",
        ];
        assert_sorted(&files, &[0, 1, 2], "protectedconfig.php", &[0, 2, 1]);
        assert_sorted(&files, &[2, 1, 0], "protectedconfig.php", &[0, 2, 1]);
    }

    /// `compareFilesByScore - avoid match scattering (bug #14879)`
    #[test]
    fn avoid_match_scattering_bug_14879() {
        let files = [
            "pkg/search/gradient/testdata/constraint_attrMatchString.yml",
            "cmd/gradient/main.go",
        ];
        assert_sorted(&files, &[0, 1], "gradientmain", &[1]);
        assert_sorted(&files, &[1, 0], "gradientmain", &[1]);
    }

    /// `compareFilesByScore - avoid match scattering (bug #14727 1)`
    #[test]
    fn avoid_match_scattering_bug_14727_1() {
        let files = ["alpha-beta-cappa.txt", "abc.txt"];
        assert_sorted(&files, &[0, 1], "abc", &[1]);
        assert_sorted(&files, &[1, 0], "abc", &[1]);
    }

    /// `compareFilesByScore - avoid match scattering (bug #14727 2)`
    #[test]
    fn avoid_match_scattering_bug_14727_2() {
        let files = ["xerxes-yak-zubba/index.js", "xyz/index.js"];
        assert_sorted(&files, &[0, 1], "xyz", &[1]);
        assert_sorted(&files, &[1, 0], "xyz", &[1]);
    }

    /// `compareFilesByScore - avoid match scattering (bug #18381)`
    #[test]
    #[ignore = "nucleo scores `AssymblyInfo.cs` 100 and `IAsynchronousTask.java` 96 for `async`: it prefers the start of a word to a run"]
    fn avoid_match_scattering_bug_18381() {
        let files = ["AssymblyInfo.cs", "IAsynchronousTask.java"];
        assert_sorted(&files, &[0, 1], "async", &[1]);
        assert_sorted(&files, &[1, 0], "async", &[1]);
    }

    /// `compareFilesByScore - avoid match scattering (bug #35572)`
    #[test]
    #[ignore = "nucleo scores the `layout.js` 245 and the `settings.js` 240 for `partisettings`: it prefers the starts of words to a run"]
    fn avoid_match_scattering_bug_35572() {
        let files = [
            "static/app/source/angluar/-admin/-organization/-settings/layout/layout.js",
            "static/app/source/angular/-admin/-project/-settings/_settings/settings.js",
        ];
        assert_sorted(&files, &[0, 1], "partisettings", &[1]);
        assert_sorted(&files, &[1, 0], "partisettings", &[1]);
    }

    /// `compareFilesByScore - avoid match scattering (bug #36810)`
    #[test]
    fn avoid_match_scattering_bug_36810() {
        let files = [
            "Trilby.TrilbyTV.Web.Portal/Views/Systems/Index.cshtml",
            "Trilby.TrilbyTV.Web.Portal/Areas/Admins/Views/Tips/Index.cshtml",
        ];
        assert_sorted(&files, &[0, 1], "tipsindex.cshtml", &[1]);
        assert_sorted(&files, &[1, 0], "tipsindex.cshtml", &[1]);
    }

    /// `compareFilesByScore - prefer shorter hit (bug #20546)`
    #[test]
    fn prefer_shorter_hit_bug_20546() {
        let files = [
            "editor/core/components/tests/list-view-spec.js",
            "editor/core/components/list-view.js",
        ];
        assert_sorted(&files, &[0, 1], "listview", &[1]);
        assert_sorted(&files, &[1, 0], "listview", &[1]);
    }

    /// `compareFilesByScore - avoid match scattering (bug #12095)`
    #[test]
    fn avoid_match_scattering_bug_12095() {
        let files = [
            "src/vs/workbench/contrib/files/common/explorerViewModel.ts",
            "src/vs/workbench/contrib/files/browser/views/explorerView.ts",
            "src/vs/workbench/contrib/files/browser/views/explorerViewer.ts",
        ];
        assert_sorted(&files, &[0, 1, 2], "filesexplorerview.ts", &[1]);
        assert_sorted(&files, &[0, 2, 1], "filesexplorerview.ts", &[1]);
    }

    /// `compareFilesByScore - prefer case match (bug #96122)`
    #[test]
    fn prefer_case_match_bug_96122() {
        let files = ["lists.php", "lib/Lists.php"];
        assert_sorted(&files, &[0, 1], "Lists.php", &[1]);
        assert_sorted(&files, &[1, 0], "Lists.php", &[1]);
    }

    /// `compareFilesByScore - prefer shorter match (bug #103052) - foo bar`
    #[test]
    fn prefer_shorter_match_bug_103052_foo_bar() {
        let files = [
            "app/emails/foo.bar.js",
            "app/emails/other-footer.other-bar.js",
        ];
        assert_sorted(&files, &[0, 1], "foo bar", &[0, 1]);
        assert_sorted(&files, &[0, 1], "foobar", &[0, 1]);
        assert_sorted(&files, &[1, 0], "foo bar", &[0, 1]);
        assert_sorted(&files, &[1, 0], "foobar", &[0, 1]);
    }

    /// `compareFilesByScore - prefer shorter match (bug #103052) - payment model`
    #[test]
    fn prefer_shorter_match_bug_103052_payment_model() {
        let files = [
            "app/components/payment/payment.model.js",
            "app/components/online-payments-history/online-payments-history.model.js",
        ];
        assert_sorted(&files, &[0, 1], "payment model", &[0, 1]);
        assert_sorted(&files, &[0, 1], "paymentmodel", &[0, 1]);
        assert_sorted(&files, &[1, 0], "payment model", &[0, 1]);
        assert_sorted(&files, &[1, 0], "paymentmodel", &[0, 1]);
    }

    /// `compareFilesByScore - prefer shorter match (bug #103052) - color`
    #[test]
    fn prefer_shorter_match_bug_103052_color() {
        let files = [
            "app/constants/color.js",
            "app/components/model/input/pick-avatar-color.js",
        ];
        assert_sorted(&files, &[0, 1], "color js", &[0, 1]);
        assert_sorted(&files, &[0, 1], "colorjs", &[0, 1]);
        assert_sorted(&files, &[1, 0], "color js", &[0, 1]);
        assert_sorted(&files, &[1, 0], "colorjs", &[0, 1]);
    }

    /// `compareFilesByScore - prefer strict case prefix`
    #[test]
    fn prefer_strict_case_prefix() {
        let files = [
            "app/constants/color.js",
            "app/components/model/input/Color.js",
        ];
        assert_sorted(&files, &[0, 1], "Color", &[1, 0]);
        assert_sorted(&files, &[1, 0], "Color", &[1, 0]);
        assert_sorted(&files, &[0, 1], "color", &[0, 1]);
        assert_sorted(&files, &[1, 0], "color", &[0, 1]);
    }

    /// `compareFilesByScore - prefer prefix (bug #103052)`
    #[test]
    fn prefer_prefix_bug_103052() {
        let files = [
            "test/smoke/src/main.ts",
            "src/vs/editor/common/services/semantikTokensProviderStyling.ts",
        ];
        assert_sorted(&files, &[0, 1], "smoke main.ts", &[0, 1]);
        assert_sorted(&files, &[1, 0], "smoke main.ts", &[0, 1]);
    }

    /// `compareFilesByScore - boost better prefix match if multiple queries are used`
    #[test]
    fn boost_better_prefix_match_if_multiple_queries_are_used() {
        let files = [
            "src/vs/workbench/services/host/browser/browserHostService.ts",
            "src/vs/workbench/browser/workbench.ts",
        ];
        assert_sorted(&files, &[0, 1], "workbench.ts browser", &[1, 0]);
        assert_sorted(&files, &[0, 1], "browser workbench.ts", &[1, 0]);
        assert_sorted(&files, &[0, 1], "browser workbench", &[1, 0]);
        assert_sorted(&files, &[0, 1], "workbench browser", &[1, 0]);
        assert_sorted(&files, &[1, 0], "workbench.ts browser", &[1, 0]);
        assert_sorted(&files, &[1, 0], "browser workbench.ts", &[1, 0]);
        assert_sorted(&files, &[1, 0], "browser workbench", &[1, 0]);
        assert_sorted(&files, &[1, 0], "workbench browser", &[1, 0]);
    }

    /// `compareFilesByScore - boost shorter prefix match if multiple queries are used`
    #[test]
    fn boost_shorter_prefix_match_if_multiple_queries_are_used() {
        let files = [
            "src/vs/workbench/node/actions/windowActions.ts",
            "src/vs/workbench/electron-node/window.ts",
        ];
        assert_sorted(&files, &[0, 1], "window node", &[1, 0]);
        assert_sorted(&files, &[0, 1], "window.ts node", &[1, 0]);
        assert_sorted(&files, &[1, 0], "window node", &[1, 0]);
        assert_sorted(&files, &[1, 0], "window.ts node", &[1, 0]);
    }

    /// `compareFilesByScore - skip preference on label match when using path sep`
    #[test]
    fn skip_preference_on_label_match_when_using_path_sep() {
        let files = ["djangosite/ufrela/def.py", "djangosite/urls/default.py"];
        assert_sorted(&files, &[0, 1], "url/def", &[1, 0]);
        assert_sorted(&files, &[1, 0], "url/def", &[1, 0]);
    }

    /// `compareFilesByScore - boost shorter prefix match if multiple queries are used (#99171)`
    #[test]
    fn boost_shorter_prefix_match_if_multiple_queries_are_used_99171() {
        let files = ["mesh_editor_lifetime_job.h", "lifetime_job.h"];
        assert_sorted(&files, &[0, 1], "m life, life m", &[1, 0]);
        assert_sorted(&files, &[1, 0], "m life, life m", &[1, 0]);
    }

    /// `compareFilesByScore - boost consecutive matches in the beginning over end`
    #[test]
    fn boost_consecutive_matches_in_the_beginning_over_end() {
        let files = [
            "src/vs/server/node/extensionHostStatusService.ts",
            "src/vs/workbench/browser/parts/notifications/notificationsStatus.ts",
        ];
        assert_sorted(&files, &[0, 1], "notStatus", &[1, 0]);
        assert_sorted(&files, &[1, 0], "notStatus", &[1, 0]);
    }
}
