//! The search view's "files to include" and "files to exclude", read as VS Code 1.150.0's
//! `QueryBuilder` reads them for a window with one folder
//! (`src/vs/workbench/services/search/common/queryBuilder.ts`, `parseSearchPaths` and the
//! functions it calls, MIT, Copyright (c) Microsoft Corporation): comma-separated, a segment that
//! starts with `./`, `../` or is absolute is a search path (a folder to search, with the glob after
//! it), any other is a glob anywhere (`a` is `**/a` and `**/a/**`, `.js` is `*.js`).

#[cfg(test)]
mod tests {
    use super::*;

    fn sorted(mut patterns: Vec<String>) -> Vec<String> {
        patterns.sort();
        patterns
    }

    fn strings(patterns: &[&str]) -> Vec<String> {
        sorted(patterns.iter().map(|p| p.to_string()).collect())
    }

    /// `fixPath` of `queryBuilder.test.ts`: a drive on Windows.
    fn fix_path(path: &str) -> String {
        if cfg!(windows) {
            format!("c:{}", path.replace('/', "\\"))
        } else {
            path.to_owned()
        }
    }

    fn uri(path: &str) -> PathBuf {
        PathBuf::from(fix_path(path))
    }

    fn root() -> PathBuf {
        uri("/foo/root")
    }

    fn search_paths(text: &str) -> Vec<(PathBuf, Vec<String>)> {
        parse_search_paths(text, Some(&root()), None)
            .search_paths
            .into_iter()
            .map(|path| (path.path, sorted(path.patterns)))
            .collect()
    }

    // From `queryBuilder.test.ts`, "parseSearchPaths 1".

    #[test]
    fn simple_includes() {
        let cases: [(&str, &[&str]); 6] = [
            ("a", &["**/a/**", "**/a"]),
            ("a/b", &["**/a/b", "**/a/b/**"]),
            ("a/b,  c", &["**/a/b", "**/c", "**/a/b/**", "**/c/**"]),
            ("a,.txt", &["**/a", "**/a/**", "**/*.txt", "**/*.txt/**"]),
            ("a,,,b", &["**/a", "**/a/**", "**/b", "**/b/**"]),
            ("**/a,b/**", &["**/a", "**/a/**", "**/b/**"]),
        ];
        for (text, expected) in cases {
            let info = parse_search_paths(text, Some(&root()), None);
            assert_eq!(sorted(info.patterns), strings(expected), "{text}");
            assert!(info.search_paths.is_empty(), "{text}");
        }
    }

    #[test]
    fn absolute_includes() {
        let with_globs = |path: &str, globs: &[&str]| (uri(path), strings(globs));
        assert_eq!(
            search_paths(&fix_path("/foo/bar")),
            [with_globs("/foo/bar", &[])]
        );
        let info = parse_search_paths(&format!("{},a", fix_path("/foo/bar")), None, None);
        assert_eq!(info.search_paths.len(), 1);
        assert_eq!(sorted(info.patterns), strings(&["**/a", "**/a/**"]));
        assert_eq!(
            search_paths(&format!("{},{}", fix_path("/foo/bar"), fix_path("/1/2"))),
            [with_globs("/foo/bar", &[]), with_globs("/1/2", &[])]
        );
        assert_eq!(
            search_paths(&format!(
                "{},{}",
                fix_path("/foo/bar"),
                fix_path("/foo/../foo/bar/fooar/..")
            )),
            [with_globs("/foo/bar", &[])]
        );
        assert_eq!(
            search_paths(&fix_path("/foo/bar/**/*.ts")),
            [with_globs("/foo/bar", &["**/*.ts", "**/*.ts/**"])]
        );
        assert_eq!(
            search_paths(&fix_path("/foo/bar/*a/b/c")),
            [with_globs("/foo/bar", &["*a/b/c", "*a/b/c/**"])]
        );
        assert_eq!(
            search_paths(&fix_path("/*a/b/c")),
            [with_globs("/", &["*a/b/c", "*a/b/c/**"])]
        );
        assert_eq!(
            search_paths(&fix_path("/foo/{b,c}ar")),
            [with_globs("/foo", &["{b,c}ar", "{b,c}ar/**"])]
        );
    }

    #[test]
    fn relative_includes_with_a_single_root_folder() {
        let in_root = |globs: &[&str]| (root(), strings(globs));
        assert_eq!(search_paths("./a"), [in_root(&["a", "a/**"])]);
        assert_eq!(search_paths("./a/"), [in_root(&["a", "a/**"])]);
        assert_eq!(
            search_paths("./a/*b/c"),
            [in_root(&["a/*b/c", "a/*b/c/**"])]
        );
        assert_eq!(
            search_paths(&format!("./a/*b/c, {}", fix_path("/project/foo"))),
            [
                in_root(&["a/*b/c", "a/*b/c/**"]),
                (uri("/project/foo"), Vec::new())
            ]
        );
        assert_eq!(
            search_paths("./a/b/,./c/d"),
            [in_root(&["a/b", "a/b/**", "c/d", "c/d/**"])]
        );
        assert_eq!(search_paths("../"), [(uri("/foo"), Vec::new())]);
        assert_eq!(search_paths(".."), [(uri("/foo"), Vec::new())]);
        assert_eq!(search_paths("..\\bar"), [(uri("/foo/bar"), Vec::new())]);
    }

    // "parseSearchPaths 2", which VS Code skips on Windows; here with a home given.

    #[test]
    fn includes_with_tilde() {
        let home = uri("/home/me");
        let info = parse_search_paths("~/foo/bar, a", None, Some(&home));
        assert_eq!(info.search_paths.len(), 1);
        assert_eq!(info.search_paths[0].path, uri("/home/me/foo/bar"));
        assert_eq!(sorted(info.patterns), strings(&["**/a", "**/a/**"]));
        let info = parse_search_paths(&fix_path("/foo/~/bar"), None, Some(&home));
        assert_eq!(info.search_paths[0].path, uri("/foo/~/bar"));
    }

    // This crate's.

    #[test]
    fn commas_in_braces_do_not_split() {
        let info = parse_search_paths("*.{ts,js}, b", Some(&root()), None);
        assert_eq!(
            sorted(info.patterns),
            strings(&["**/*.{ts,js}", "**/*.{ts,js}/**", "**/b", "**/b/**"])
        );
    }

    #[test]
    fn a_relative_search_path_needs_a_folder() {
        assert!(parse_search_paths("./a", None, None).is_empty());
    }

    #[test]
    fn globs_match_relative_paths_ignoring_case_when_asked() {
        let info = parse_search_paths("src, .md", Some(&root()), None);
        let globs = Globs::new(&info.patterns, true);
        assert!(globs.is_match("src/main.rs"));
        assert!(globs.is_match("crates/a/SRC/lib.rs"));
        assert!(globs.is_match("README.MD"));
        assert!(!globs.is_match("crates/a/lib.rs"));
        let globs = Globs::new(&info.patterns, false);
        assert!(!globs.is_match("README.MD"));
        assert!(Globs::new(&[], false).is_empty());
    }
}
