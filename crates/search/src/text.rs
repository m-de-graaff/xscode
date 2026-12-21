//! Text search: the files of the folder (or the search paths) walked on every core and each
//! searched with ripgrep's searcher, the files that match streamed back as they are found. Follows
//! VS Code 1.150.0 (MIT, Copyright (c) Microsoft Corporation): `searchService.ts`
//! (`textSearchSplitSyncAsync`: the open editors' text is searched first and stands in for what
//! is on disk), `ripgrepTextSearchEngine.ts` (what is searched and how a match becomes a result,
//! `--max-count`, binary files skipped) and `search.ts` (`TextSearchMatch`: the preview of a match
//! on one long line, `DEFAULT_MAX_SEARCH_RESULTS`). Lines are counted from 0 and columns in
//! characters, as the editor counts them.

#[cfg(test)]
mod tests {
    use std::fs;

    use settings::Settings;

    use super::*;
    use crate::paths::parse_search_paths;

    // From `search.test.ts`, "TextSearchResult".

    fn one_line(text: &str, result: &TextSearchMatch) {
        assert_eq!(result.ranges.len(), 1);
        let preview = result.ranges[0].preview;
        // `substring`, which stops at the end.
        let chars: Vec<char> = result.preview_text.chars().collect();
        let end = preview.end_column.min(chars.len());
        let found: String = chars[preview.start_column.min(end)..end].iter().collect();
        assert_eq!(found, text);
    }

    const OPTIONS_1: PreviewOptions = PreviewOptions {
        match_lines: 1,
        chars_per_line: 100,
    };

    #[test]
    fn empty_without_and_with_preview_options() {
        let range = TextRange::one_line(5, 0, 0);
        for options in [None, Some(OPTIONS_1)] {
            let result = TextSearchMatch::new("", &[range], options);
            assert_eq!(result.ranges[0].source, range);
            one_line("", &result);
        }
    }

    #[test]
    fn short_without_and_with_preview_options() {
        let range = TextRange::one_line(5, 4, 7);
        for options in [None, Some(OPTIONS_1)] {
            let result = TextSearchMatch::new("foo bar", &[range], options);
            assert_eq!(result.ranges[0].source, range);
            one_line("bar", &result);
        }
    }

    #[test]
    fn leading_trailing_and_middle() {
        let range = TextRange::one_line(5, 25, 28);
        let result = TextSearchMatch::new("long text very long text foo", &[range], Some(OPTIONS_1));
        one_line("foo", &result);
        let long = "long text very long text long text very long text long text very long text long text very long text long text very long text";
        let result = TextSearchMatch::new(
            &format!("foo {long}"),
            &[TextRange::one_line(5, 0, 3)],
            Some(OPTIONS_1),
        );
        one_line("foo", &result);
        let result = TextSearchMatch::new(
            "long text very long text long foo text very long text long text very long text long text very long text long text very long text",
            &[TextRange::one_line(5, 30, 33)],
            Some(OPTIONS_1),
        );
        one_line("foo", &result);
    }

    #[test]
    fn truncating_match() {
        let options = PreviewOptions {
            match_lines: 1,
            chars_per_line: 1,
        };
        let result = TextSearchMatch::new("foo bar", &[TextRange::one_line(0, 4, 7)], Some(options));
        one_line("b", &result);
    }

    #[test]
    fn one_line_of_multiline_match() {
        let options = PreviewOptions {
            match_lines: 1,
            chars_per_line: 10_000,
        };
        let range = TextRange::new(5, 4, 6, 3);
        let result = TextSearchMatch::new("foo bar\nfoo bar", &[range], Some(options));
        assert_eq!(result.ranges[0].source, range);
        assert_eq!(result.preview_text, "foo bar\nfoo bar");
        assert_eq!(result.ranges[0].preview, TextRange::new(0, 4, 1, 3));
    }

    #[test]
    fn compacts_multiple_ranges_on_long_lines() {
        let options = PreviewOptions {
            match_lines: 1,
            chars_per_line: 10,
        };
        let ranges = [
            TextRange::one_line(5, 4, 7),
            TextRange::one_line(5, 133, 136),
            TextRange::one_line(5, 141, 144),
        ];
        let digits = "1234567890".repeat(12);
        let result = TextSearchMatch::new(
            &format!("foo bar {digits} foo bar baz bar"),
            &ranges,
            Some(options),
        );
        let previews: Vec<TextRange> = result.ranges.iter().map(|r| r.preview).collect();
        assert_eq!(
            previews,
            [
                TextRange::one_line(0, 4, 7),
                TextRange::one_line(0, 42, 45),
                TextRange::one_line(0, 50, 53)
            ]
        );
        assert_eq!(
            result.preview_text,
            "foo bar 123456⟪ 117 characters skipped ⟫o bar baz bar"
        );
    }

    #[test]
    fn trims_line_endings() {
        let range = TextRange::one_line(5, 3, 5);
        let options = Some(PreviewOptions {
            match_lines: 1,
            chars_per_line: 10_000,
        });
        assert_eq!(TextSearchMatch::new("foo bar\n", &[range], options).preview_text, "foo bar");
        assert_eq!(TextSearchMatch::new("foo bar\r\n", &[range], options).preview_text, "foo bar");
    }

    // The search itself.

    fn folder(files: &[(&str, &str)]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for (path, text) in files {
            let path = dir.path().join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        dir
    }

    fn search_in(dir: &Path, pattern: &str) -> TextSearch {
        let query = TextQuery::new(pattern, false, false, false, false);
        TextSearch::new(
            query,
            Some(dir.to_owned()),
            FileSearchOptions::new(&Settings::default()),
        )
    }

    /// Runs a search: the results by path relative to the folder, and the summary.
    fn run(search: &TextSearch, open: &[OpenText]) -> (Vec<(String, FileResult)>, SearchSummary) {
        let found = Mutex::new(Vec::new());
        let cancel = AtomicBool::new(false);
        let summary = search_text(search, open, &cancel, &|result| {
            found.lock().unwrap().push(result);
        })
        .unwrap();
        let folder = search.folder.clone().unwrap_or_default();
        let mut found: Vec<(String, FileResult)> = found
            .into_inner()
            .unwrap()
            .into_iter()
            .map(|result| {
                let name = result
                    .path
                    .strip_prefix(&folder)
                    .unwrap_or(&result.path)
                    .to_string_lossy()
                    .replace('\\', "/");
                (name, result)
            })
            .collect();
        found.sort_by(|a, b| a.0.cmp(&b.0));
        (found, summary)
    }

    fn names(found: &[(String, FileResult)]) -> Vec<&str> {
        found.iter().map(|(name, _)| name.as_str()).collect()
    }

    #[test]
    fn each_line_that_matches_is_a_match_with_its_ranges() {
        let dir = folder(&[("a.txt", "one foo two foo\nnone\r\nFOO end\r\n"), ("b.txt", "nothing")]);
        let (found, summary) = run(&search_in(dir.path(), "foo"), &[]);
        assert_eq!(names(&found), ["a.txt"]);
        let matches = &found[0].1.matches;
        assert_eq!(matches.len(), 2);
        assert_eq!(matches[0].preview_text, "one foo two foo");
        let sources: Vec<TextRange> = matches[0].ranges.iter().map(|r| r.source).collect();
        assert_eq!(sources, [TextRange::one_line(0, 4, 7), TextRange::one_line(0, 12, 15)]);
        assert_eq!(matches[1].preview_text, "FOO end");
        assert_eq!(matches[1].ranges[0].source, TextRange::one_line(2, 0, 3));
        assert_eq!(summary.matches, 3);
        assert_eq!(summary.files, 1);
        assert!(!summary.limit_hit);
    }

    #[test]
    fn columns_count_characters() {
        let dir = folder(&[("a.txt", "héllo wörld foo")]);
        let (found, _) = run(&search_in(dir.path(), "foo"), &[]);
        assert_eq!(found[0].1.matches[0].ranges[0].source, TextRange::one_line(0, 12, 15));
    }

    #[test]
    fn a_match_can_span_lines() {
        let dir = folder(&[("a.txt", "x\r\nend\r\nstart y\r\n")]);
        let mut search = search_in(dir.path(), "end\\nstart");
        search.query = TextQuery::new("end\\nstart", true, false, false, false);
        let (found, _) = run(&search, &[]);
        let matched = &found[0].1.matches[0];
        assert_eq!(matched.ranges[0].source, TextRange::new(1, 0, 2, 5));
        assert_eq!(matched.preview_text, "end\r\nstart y");
    }

    #[test]
    fn ignored_and_excluded_files_are_left_out_unless_asked() {
        let dir = folder(&[
            (".gitignore", "built/\n"),
            ("built/a.txt", "foo"),
            ("node_modules/m/a.txt", "foo"),
            ("src/a.txt", "foo"),
            (".hidden/a.txt", "foo"),
        ]);
        let search = search_in(dir.path(), "foo");
        assert_eq!(names(&run(&search, &[]).0), [".hidden/a.txt", "src/a.txt"]);
        let mut all = search.clone();
        all.use_excludes_and_ignore_files = false;
        assert_eq!(
            names(&run(&all, &[]).0),
            [".hidden/a.txt", "built/a.txt", "node_modules/m/a.txt", "src/a.txt"]
        );
    }

    #[test]
    fn files_to_include_and_exclude_narrow_the_search() {
        let dir = folder(&[
            ("src/a.rs", "foo"),
            ("src/b.ts", "foo"),
            ("src/deep/c.rs", "foo"),
            ("docs/d.rs", "foo"),
        ]);
        let mut search = search_in(dir.path(), "foo");
        search.includes = parse_search_paths("*.rs", Some(dir.path()), None);
        assert_eq!(names(&run(&search, &[]).0), ["docs/d.rs", "src/a.rs", "src/deep/c.rs"]);
        search.excludes = parse_search_paths("deep", Some(dir.path()), None);
        assert_eq!(names(&run(&search, &[]).0), ["docs/d.rs", "src/a.rs"]);
        search.includes = parse_search_paths("./src", Some(dir.path()), None);
        search.excludes = parse_search_paths("./src/deep", Some(dir.path()), None);
        assert_eq!(names(&run(&search, &[]).0), ["src/a.rs", "src/b.ts"]);
    }

    #[test]
    fn binary_files_are_skipped() {
        let dir = folder(&[("a.bin", "foo\0bar"), ("b.txt", "foo")]);
        assert_eq!(names(&run(&search_in(dir.path(), "foo"), &[]).0), ["b.txt"]);
    }

    #[test]
    fn an_open_editors_text_stands_in_for_its_file() {
        let dir = folder(&[("a.txt", "foo"), ("b.txt", "bar")]);
        let open = [
            OpenText {
                path: dir.path().join("a.txt"),
                text: "changed".into(),
            },
            OpenText {
                path: dir.path().join("b.txt"),
                text: "now foo".into(),
            },
            OpenText {
                path: PathBuf::from("Untitled-1"),
                text: "foo untitled".into(),
            },
        ];
        let (found, _) = run(&search_in(dir.path(), "foo"), &open);
        assert_eq!(names(&found), ["Untitled-1", "b.txt"]);
        assert_eq!(found[1].1.matches[0].preview_text, "now foo");

        let mut only_open = search_in(dir.path(), "foo");
        only_open.only_open_editors = true;
        let open = [OpenText {
            path: dir.path().join("b.txt"),
            text: "foo".into(),
        }];
        assert_eq!(names(&run(&only_open, &open).0), ["b.txt"]);
    }

    #[test]
    fn the_search_stops_at_max_results() {
        let dir = folder(&[("a.txt", "foo foo\nfoo\n"), ("b.txt", "foo foo foo")]);
        let mut search = search_in(dir.path(), "foo");
        search.max_results = Some(4);
        let (found, summary) = run(&search, &[]);
        let total: usize = found.iter().map(|(_, result)| result.count()).sum();
        assert_eq!(total, 4);
        assert!(summary.limit_hit);
        assert_eq!(summary.matches, 4);
        search.max_results = Some(6);
        let (_, summary) = run(&search, &[]);
        assert!(!summary.limit_hit);
    }

    #[test]
    fn a_cancelled_search_reports_nothing_more() {
        let dir = folder(&[("a.txt", "foo")]);
        let search = search_in(dir.path(), "foo");
        let cancel = AtomicBool::new(true);
        let found = AtomicUsize::new(0);
        let summary = search_text(&search, &[], &cancel, &|_| {
            found.fetch_add(1, Ordering::Relaxed);
        })
        .unwrap();
        assert!(summary.cancelled);
        assert_eq!(found.load(Ordering::Relaxed), 0);
    }

    #[test]
    fn context_lines_come_with_the_matches() {
        let dir = folder(&[("a.txt", "one\ntwo\nfoo\nfour\nfive\n")]);
        let mut search = search_in(dir.path(), "foo");
        search.context_lines = 1;
        let (found, _) = run(&search, &[]);
        let context: Vec<(usize, &str)> = found[0]
            .1
            .context
            .iter()
            .map(|line| (line.line, line.text.as_str()))
            .collect();
        assert_eq!(context, [(1, "two"), (3, "four")]);
    }

    #[test]
    fn a_broken_regex_is_an_error() {
        let dir = folder(&[]);
        let mut search = search_in(dir.path(), "a(");
        search.query = TextQuery::new("a(", true, false, false, false);
        let cancel = AtomicBool::new(false);
        assert!(search_text(&search, &[], &cancel, &|_| {}).is_err());
    }
}
