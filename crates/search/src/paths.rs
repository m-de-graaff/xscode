//! The search view's "files to include" and "files to exclude", read as VS Code 1.150.0's
//! `QueryBuilder` reads them for a window with one folder
//! (`src/vs/workbench/services/search/common/queryBuilder.ts`, `parseSearchPaths` and the
//! functions it calls, MIT, Copyright (c) Microsoft Corporation): comma-separated, a segment that
//! starts with `./`, `../` or is absolute is a search path (a folder to search, with the glob after
//! it), any other is a glob anywhere (`a` is `**/a` and `**/a/**`, `.js` is `*.js`).

use std::path::{Component, Path, PathBuf};

use globset::{GlobBuilder, GlobSet, GlobSetBuilder};

/// A folder to search, and the globs below it that a file must match (none: every file).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchPath {
    pub path: PathBuf,
    pub patterns: Vec<String>,
}

/// `ISearchPathsInfo`: the search paths, and the globs that hold anywhere.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SearchPaths {
    pub search_paths: Vec<SearchPath>,
    pub patterns: Vec<String>,
}

impl SearchPaths {
    pub fn is_empty(&self) -> bool {
        self.search_paths.is_empty() && self.patterns.is_empty()
    }
}

/// `parseSearchPaths` after `normalizeSlashes`. `folder` is the folder open in the window, and
/// `home` the user's home for `~/`. A relative search path with no folder open is left out, as
/// VS Code leaves it out with no workspace.
pub fn parse_search_paths(text: &str, folder: Option<&Path>, home: Option<&Path>) -> SearchPaths {
    let text = text.replace('\\', "/");
    let mut info = SearchPaths::default();
    let mut search_paths: Vec<SearchPath> = Vec::new();
    for segment in split_glob_aware(&text, ',') {
        let segment = segment.trim();
        if segment.is_empty() {
            continue;
        }
        let segment = untildify(segment, home);
        if is_search_path(&segment) {
            for (path, pattern) in expand_search_path(&segment, folder) {
                match search_paths.iter_mut().find(|found| found.path == path) {
                    Some(found) => found.patterns.extend(pattern),
                    None => search_paths.push(SearchPath {
                        path,
                        patterns: pattern.into_iter().collect(),
                    }),
                }
            }
        } else {
            let mut pattern = segment.trim_end_matches('/').to_owned();
            if pattern.starts_with('.') {
                // ".js" is "*.js".
                pattern.insert(0, '*');
            }
            for glob in expand_global_glob(&pattern) {
                if !info.patterns.contains(&glob) {
                    info.patterns.push(glob);
                }
            }
        }
    }
    info.search_paths = search_paths;
    info
}

/// `path.isAbsolute(segment) || /^\.\.?([\/\\]|$)/.test(segment)`.
fn is_search_path(segment: &str) -> bool {
    is_absolute(segment)
        || segment == "."
        || segment == ".."
        || segment.starts_with("./")
        || segment.starts_with("../")
}

/// Node's `path.isAbsolute` on the platform: a leading slash, or on Windows a drive too.
fn is_absolute(path: &str) -> bool {
    if path.starts_with('/') {
        return true;
    }
    if cfg!(windows) {
        let bytes = path.as_bytes();
        return bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':';
    }
    false
}

/// `untildify`: `~/` and `~` alone name the home folder.
fn untildify(segment: &str, home: Option<&Path>) -> String {
    let Some(home) = home else {
        return segment.to_owned();
    };
    let home = home.to_string_lossy().replace('\\', "/");
    if segment == "~" {
        home
    } else if let Some(rest) = segment.strip_prefix("~/") {
        format!("{}/{rest}", home.trim_end_matches('/'))
    } else {
        segment.to_owned()
    }
}

/// `expandSearchPathPatterns` for one search path: the folders it names, each with its glob, the
/// glob also with `/**` after it.
fn expand_search_path(segment: &str, folder: Option<&Path>) -> Vec<(PathBuf, Option<String>)> {
    let (path_portion, glob_portion) = split_glob_from_path(segment);
    let glob_portion = glob_portion.map(|glob| normalize_glob_pattern(&glob));
    let (path, pattern) = if is_absolute(&path_portion) {
        (normalize(Path::new(&path_portion)), None)
    } else {
        let Some(folder) = folder else {
            return Vec::new();
        };
        if path_portion == ".." || path_portion.starts_with("../") {
            (normalize(&folder.join(&path_portion)), None)
        } else {
            let pattern = normalize_glob_pattern(&path_portion);
            let pattern = (!pattern.is_empty() && pattern != ".").then_some(pattern);
            (folder.to_owned(), pattern)
        }
    };
    let pattern = match (pattern, glob_portion) {
        (Some(pattern), Some(glob)) => Some(format!("{pattern}/{glob}")),
        (pattern, glob) => pattern.or(glob),
    };
    match pattern {
        Some(pattern) if !pattern.ends_with("**") => {
            let below = format!("{pattern}/**");
            vec![(path.clone(), Some(pattern)), (path, Some(below))]
        }
        pattern => vec![(path, pattern)],
    }
}

/// `splitGlobFromPath`: the folders before the first glob character, and the rest.
fn split_glob_from_path(search_path: &str) -> (String, Option<String>) {
    if let Some(glob_at) = search_path.find(['*', '{', '}', '(', ')', '[', ']', '?'])
        && let Some(slash) = search_path[..glob_at].rfind(['/', '\\'])
    {
        let mut path_portion = search_path[..slash].to_owned();
        if !path_portion.contains(['/', '\\']) {
            // The only slash: "", "C:" or "." with a slash after it.
            path_portion.push('/');
        }
        return (path_portion, Some(search_path[slash + 1..].to_owned()));
    }
    (search_path.to_owned(), None)
}

/// `normalizeGlobPattern`: no leading `./`, no trailing slashes.
fn normalize_glob_pattern(pattern: &str) -> String {
    let pattern = pattern.replace('\\', "/");
    let pattern = pattern.strip_prefix("./").unwrap_or(&pattern);
    pattern.trim_end_matches('/').to_owned()
}

/// `expandGlobalGlob`: a glob anywhere, and anything below what it matches.
fn expand_global_glob(pattern: &str) -> Vec<String> {
    [format!("**/{pattern}/**"), format!("**/{pattern}")]
        .into_iter()
        .map(|glob| glob.replace("**/**", "**"))
        .collect()
}

/// `glob.splitGlobAware`: splits at `separator` outside braces and brackets.
pub fn split_glob_aware(pattern: &str, separator: char) -> Vec<String> {
    let mut segments = Vec::new();
    let mut current = String::new();
    let (mut in_braces, mut in_brackets) = (false, false);
    for c in pattern.chars() {
        match c {
            c if c == separator && !in_braces && !in_brackets => {
                segments.push(std::mem::take(&mut current));
                continue;
            }
            '{' => in_braces = true,
            '}' => in_braces = false,
            '[' => in_brackets = true,
            ']' => in_brackets = false,
            _ => {}
        }
        current.push(c);
    }
    segments.push(current);
    segments
}

/// `path.normalize`: `.` and `..` resolved without touching the disk.
fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    out.push("..");
                }
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// Globs matched against a path relative to the folder searched, `/` between its parts. Case is
/// ignored on Windows, as `ignoreGlobCase` has it there.
#[derive(Debug, Clone)]
pub struct Globs {
    set: GlobSet,
    count: usize,
}

impl Globs {
    pub fn new(patterns: &[String], ignore_case: bool) -> Self {
        let mut builder = GlobSetBuilder::new();
        let mut count = 0;
        for pattern in patterns {
            if let Ok(glob) = GlobBuilder::new(pattern)
                .literal_separator(true)
                .case_insensitive(ignore_case)
                .build()
            {
                builder.add(glob);
                count += 1;
            }
        }
        Self {
            set: builder.build().unwrap_or_else(|_| GlobSet::empty()),
            count,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    pub fn is_match(&self, relative: &str) -> bool {
        self.set.is_match(relative)
    }
}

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
