//! The Search view's results: the files that matched, each with its matches, as VS Code 1.150.0's
//! search tree model keeps them (`src/vs/workbench/contrib/search/browser/searchTreeModel/`:
//! `match.ts` for a match's preview and replacement, `fileMatch.ts`, `folderMatch.ts`), ordered as
//! `searchCompare.ts` orders them, and laid out as the rows of the view's list or tree. MIT,
//! Copyright (c) Microsoft Corporation. No GPUI here: the view draws the rows.

#[cfg(test)]
mod tests {
    use search::{RangeLocation, TextSearchMatch};

    use super::*;

    fn one_line(line: usize, start: usize, end: usize) -> TextRange {
        TextRange::one_line(line, start, end)
    }

    fn raw(path: &str, matches: Vec<TextSearchMatch>) -> FileResult {
        FileResult {
            path: PathBuf::from(path),
            matches,
            context: Vec::new(),
        }
    }

    /// A line with its matches, as the search sends it without a preview cut.
    fn found(text: &str, ranges: &[TextRange]) -> TextSearchMatch {
        TextSearchMatch::new(text, ranges, None)
    }

    // From `searchResult.test.ts`, with lines and columns from 0.

    #[test]
    fn line_match() {
        let found = ResultMatch::new(1, vec!["0 foo bar".into()], one_line(0, 2, 5), one_line(1, 0, 5));
        assert_eq!(found.text(), "0 foo bar");
        assert_eq!(found.range, one_line(1, 0, 5));
        assert_eq!(found.full_match_text(false), "foo");
        assert_eq!(found.full_match_text(true), "0 foo bar");
    }

    #[test]
    fn line_match_remove() {
        let mut results = SearchResults::default();
        results.add(raw("/folder/file.txt", vec![found("foo bar", &[one_line(1, 0, 3)])]));
        let id = results.files()[0].matches[0].id;
        assert!(results.remove_match(Path::new("/folder/file.txt"), id));
        assert!(results.is_empty());
    }

    #[test]
    fn file_match_name() {
        let file = FileMatches {
            path: PathBuf::from("/folder/file.txt"),
            matches: Vec::new(),
            modified: None,
        };
        assert_eq!(file.name(), "file.txt");
    }

    #[test]
    fn adding_raw_matches_adds_files_with_line_matches() {
        let mut results = SearchResults::default();
        results.add(raw(
            "/1",
            vec![
                found("preview 1", &[one_line(1, 1, 4)]),
                found("preview 1", &[one_line(1, 4, 11)]),
                found("preview 2", &[one_line(1, 0, 1)]),
            ],
        ));
        results.add(raw("/2", vec![found("preview 2", &[one_line(1, 0, 1)])]));
        assert_eq!(results.match_count(), 4);
        assert_eq!(results.file_count(), 2);
        let matches = &results.files()[0].matches;
        // In the order they are in the file.
        assert_eq!(matches[0].text(), "preview 2");
        assert_eq!(matches[0].range, one_line(1, 0, 1));
        assert_eq!(matches[1].range, one_line(1, 1, 4));
        assert_eq!(matches[2].range, one_line(1, 4, 11));
    }

    #[test]
    fn a_line_with_two_matches_is_two_matches() {
        let mut results = SearchResults::default();
        results.add(raw("/a", vec![found("foo bar foo", &[one_line(0, 0, 3), one_line(0, 8, 11)])]));
        let matches = &results.files()[0].matches;
        assert_eq!(matches.len(), 2);
        assert_eq!(matches[1].match_string(), "foo");
        assert_ne!(matches[0].id, matches[1].id);
    }

    // `searchViewlet.test.ts`, "Comparer" and "Advanced Comparer".

    fn file(path: &str) -> FileMatches {
        FileMatches {
            path: PathBuf::from(path),
            matches: Vec::new(),
            modified: None,
        }
    }

    #[test]
    fn files_compare_by_path_then_by_the_sort_order() {
        let default = SearchSortOrder::Default;
        assert_eq!(compare_files(&file("/foo"), &file("/with/path"), default), Ordering::Less);
        assert_eq!(compare_files(&file("/with/path"), &file("/foo"), default), Ordering::Greater);
        assert_eq!(compare_files(&file("/foo"), &file("/foo"), default), Ordering::Equal);
        assert_eq!(compare_files(&file("/with/path"), &file("/with/path/foo"), default), Ordering::Less);
        let foo10 = file("/with/path/foo10");
        let foo1 = file("/with/path2/foo1");
        assert_eq!(compare_files(&foo10, &foo1, default), Ordering::Less);
        assert_eq!(compare_files(&foo10, &foo1, SearchSortOrder::FileNames), Ordering::Greater);
        assert_eq!(
            compare_files(&file("/with/path/bar.a"), &file("/with/path/bar.b"), SearchSortOrder::Type),
            Ordering::Less
        );
    }

    #[test]
    fn files_compare_by_count_and_by_time() {
        let mut results = SearchResults::default();
        results.add(raw("/a", vec![found("x", &[one_line(0, 0, 1)])]));
        results.add(raw("/b", vec![found("x x", &[one_line(0, 0, 1), one_line(0, 2, 3)])]));
        assert_eq!(results.sorted(SearchSortOrder::CountDescending), [1, 0]);
        assert_eq!(results.sorted(SearchSortOrder::CountAscending), [0, 1]);
        let now = SystemTime::now();
        results.file_mut(Path::new("/a")).unwrap().modified = Some(now);
        results.file_mut(Path::new("/b")).unwrap().modified = Some(now - std::time::Duration::from_secs(5));
        assert_eq!(results.sorted(SearchSortOrder::Modified), [0, 1]);
    }

    // `searchModel.test.ts`, "getReplaceString returns proper replace string for regExpressions".

    #[test]
    fn the_replace_string_comes_from_the_matched_text() {
        let found = ResultMatch::new(1, vec!["preview 1".into()], one_line(0, 1, 4), one_line(1, 1, 4));
        let query = |pattern: &str, is_regex: bool| search::TextQuery {
            pattern: pattern.into(),
            is_regex,
            ..Default::default()
        };
        for (pattern, is_regex) in [("re", false), ("re", true), ("re(?:vi)", true), ("r(e)(?:vi)", true)] {
            let replace = ReplacePattern::new("hello", &query(pattern, is_regex)).unwrap();
            assert_eq!(found.replace_string(&replace, false), "hello", "{pattern}");
        }
        let replace = ReplacePattern::new("hello$1", &query("r(e)(?:vi)", true)).unwrap();
        assert_eq!(found.replace_string(&replace, false), "helloe");
    }

    // The rest is this module's.

    #[test]
    fn lcut_keeps_the_end_from_a_word() {
        assert_eq!(lcut("foo bar", 26, "…"), "foo bar");
        assert_eq!(lcut("   foo", 26, "…"), "foo");
        let long = "a very long line of text before the match ";
        let cut = lcut(long, 26, "…");
        assert!(cut.starts_with('…'), "{cut}");
        assert!(cut.chars().count() <= 27, "{cut}");
        assert!(long.ends_with(cut.trim_start_matches('…')), "{cut}");
    }

    #[test]
    fn a_preview_shows_a_little_before_and_at_most_250_characters() {
        let text = format!("{}needle{}", "word ".repeat(20), "x".repeat(400));
        let start = 100;
        let found = ResultMatch::new(1, vec![text.clone()], one_line(0, start, start + 6), one_line(0, start, start + 6));
        let preview = found.preview();
        assert_eq!(preview.inside, "needle");
        assert_eq!(preview.full_before, "word ".repeat(20));
        assert!(preview.before.starts_with('…'));
        let total = preview.before.chars().count() + preview.inside.len() + preview.after.len();
        assert_eq!(total, MAX_PREVIEW_CHARS);
    }

    fn results_in(folder: &str, files: &[(&str, usize)]) -> SearchResults {
        let mut results = SearchResults::new(Some(PathBuf::from(folder)));
        for (path, count) in files {
            let ranges: Vec<TextRange> = (0..*count).map(|at| one_line(at, 0, 1)).collect();
            let matches = ranges.iter().map(|range| found("x", &[*range])).collect();
            results.add(raw(&format!("{folder}/{path}"), matches));
        }
        results
    }

    fn describe(results: &SearchResults, rows: &[Row]) -> Vec<String> {
        rows.iter()
            .map(|row| {
                let indent = "  ".repeat(row.depth);
                match &row.kind {
                    RowKind::Folder { label, count, .. } => format!("{indent}{label}/ ({count})"),
                    RowKind::File { file } => format!("{indent}{}", results.files()[*file].name()),
                    RowKind::Match { index, .. } => format!("{indent}#{index}"),
                }
            })
            .collect()
    }

    #[test]
    fn the_list_has_files_with_their_matches() {
        let results = results_in("/w", &[("src/b.rs", 1), ("a.rs", 2)]);
        let rows = results.rows(
            SearchViewMode::List,
            SearchSortOrder::Default,
            CollapseResults::AlwaysExpand,
            &HashMap::new(),
        );
        assert_eq!(describe(&results, &rows), ["a.rs", "  #0", "  #1", "b.rs", "  #0"]);
        let b = &results.files()[0];
        assert_eq!(results.description(b).as_deref(), Some("src"));
        assert_eq!(results.description(&results.files()[1]), None);
    }

    #[test]
    fn the_tree_has_folders_first_with_lone_folders_shown_as_one() {
        let results = results_in(
            "/w",
            &[("a.rs", 1), ("crates/ui/src/x.rs", 1), ("crates/ui/src/y.rs", 2), ("docs/z.md", 1)],
        );
        let rows = results.rows(
            SearchViewMode::Tree,
            SearchSortOrder::Default,
            CollapseResults::AlwaysCollapse,
            &HashMap::new(),
        );
        assert_eq!(
            describe(&results, &rows),
            [
                "crates/ui/src/ (3)",
                "  x.rs",
                "  y.rs",
                "docs/ (1)",
                "  z.md",
                "a.rs"
            ]
        );
        assert!(rows[1].collapsed);
        // A folder collapsed by the user hides what is in it.
        let mut expanded = HashMap::new();
        expanded.insert(PathBuf::from("/w/crates/ui/src"), false);
        let rows = results.rows(
            SearchViewMode::Tree,
            SearchSortOrder::Default,
            CollapseResults::AlwaysCollapse,
            &expanded,
        );
        assert_eq!(describe(&results, &rows), ["crates/ui/src/ (3)", "docs/ (1)", "  z.md", "a.rs"]);
    }

    #[test]
    fn auto_collapse_expands_files_with_fewer_than_ten_matches() {
        let results = results_in("/w", &[("few.rs", 9), ("many.rs", 10)]);
        let rows = results.rows(
            SearchViewMode::List,
            SearchSortOrder::Default,
            CollapseResults::Auto,
            &HashMap::new(),
        );
        let files: Vec<(String, bool)> = rows
            .iter()
            .filter_map(|row| match row.kind {
                RowKind::File { file } => Some((results.files()[file].name(), row.collapsed)),
                _ => None,
            })
            .collect();
        assert_eq!(files, [("few.rs".into(), false), ("many.rs".into(), true)]);
        assert_eq!(rows.len(), 2 + 9);
    }

    #[test]
    fn removing_a_folder_takes_its_files() {
        let mut results = results_in("/w", &[("a/x.rs", 1), ("a/b/y.rs", 1), ("c/z.rs", 1)]);
        results.remove_folder(Path::new("/w/a"));
        assert_eq!(results.file_count(), 1);
        assert!(results.file(Path::new("/w/c/z.rs")).is_some());
        assert!(results.remove_file(Path::new("/w/c/z.rs")));
        assert!(results.is_empty());
    }

    #[test]
    fn replaced_text_puts_each_replacement_in_its_place() {
        let text = "foo bar\r\nbar foo\néé foo";
        let replaced = replaced_text(
            text,
            &[
                (one_line(1, 4, 7), "X".into()),
                (one_line(0, 0, 3), "Y".into()),
                (one_line(2, 3, 6), "Z".into()),
            ],
        );
        assert_eq!(replaced, "Y bar\r\nbar X\néé Z");
        // Over a line break.
        let replaced = replaced_text("ab\r\ncd", &[(TextRange::new(0, 1, 1, 1), "-".into())]);
        assert_eq!(replaced, "a-d");
    }

    #[test]
    fn a_preview_over_several_lines_shows_its_first() {
        let mut results = SearchResults::default();
        results.add(raw(
            "/a",
            vec![TextSearchMatch {
                preview_text: "end\r\nstart y".into(),
                ranges: vec![RangeLocation {
                    source: TextRange::new(1, 0, 2, 5),
                    preview: TextRange::new(0, 0, 1, 5),
                }],
            }],
        ));
        let found = &results.files()[0].matches[0];
        assert_eq!(found.text(), "end");
        assert_eq!(found.match_string(), "end");
        assert_eq!(found.full_match_text(false), "end\nstart");
    }
}
