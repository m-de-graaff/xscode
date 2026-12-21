//! What the explorer hides, and quick open leaves out: `files.exclude`, with its `when` siblings and its `!` exceptions, and
//! with `explorer.excludeGitIgnore` what the `.gitignore` files ignore. Follows VS Code 1.150.0's
//! `FilesFilter` (`src/vs/workbench/contrib/files/browser/views/explorerViewer.ts`) and
//! `parseExcludeExpression` and `evaluateExcludeTreeEntry` of `src/vs/base/common/glob.ts` (MIT,
//! Copyright (c) Microsoft Corporation). Glob patterns are matched with `globset`, against the path
//! relative to the folder with `/` between its parts.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use globset::{GlobBuilder, GlobMatcher, GlobSet, GlobSetBuilder};
use ignore::Match;
use ignore::gitignore::{Gitignore, GitignoreBuilder};
use settings::{ExcludeRule, GlobMap};

/// Folders whose insides the exceptions do not show unless they name them.
const VERSION_CONTROL_FOLDERS: [&str; 4] = [".git", ".svn", ".hg", ".jj"];

/// An item to decide on.
pub struct Entry<'a> {
    /// Relative to the folder, `/` between the parts.
    pub path: &'a str,
    pub name: &'a str,
    pub is_folder: bool,
    /// Its folder is hidden, or shown only because an exception lies below it.
    pub parent_excluded: bool,
    /// Ignored by a `.gitignore`, with `explorer.excludeGitIgnore`.
    pub git_ignored: bool,
}

/// What to do with an item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Verdict {
    pub excluded: bool,
    /// Shown: not excluded, or a folder that leads to an exception.
    pub visited: bool,
}

/// `files.exclude`, parsed.
pub struct Excludes {
    patterns: Vec<(GlobMatcher, Option<String>)>,
    exceptions: GlobSet,
    /// The exceptions' segments, to tell whether one could match below a folder.
    exception_segments: Vec<Vec<Segment>>,
    /// The version control folders no exception names.
    skipped: Vec<String>,
    ignore_case: bool,
}

enum Segment {
    Globstar,
    Glob(GlobMatcher),
}

impl Excludes {
    pub fn new(map: &GlobMap, ignore_case: bool) -> Self {
        let glob = |pattern: &str| {
            GlobBuilder::new(pattern)
                .literal_separator(true)
                .case_insensitive(ignore_case)
                .build()
                .ok()
        };
        let mut patterns = Vec::new();
        let mut exceptions = GlobSetBuilder::new();
        let mut exception_segments = Vec::new();
        let mut named = Vec::new();
        for (key, rule) in map.iter() {
            if let Some(exception) = key.trim_start().strip_prefix('!') {
                let exception = exception.trim().trim_end_matches('/');
                let absolute = exception.starts_with('/') || exception.contains(':');
                if *rule != ExcludeRule::Always || exception.is_empty() || absolute {
                    continue;
                }
                let Some(direct) = glob(exception) else {
                    continue;
                };
                exceptions.add(direct);
                if let Some(below) = glob(&format!("{exception}/**")) {
                    exceptions.add(below);
                }
                let segments = exception
                    .split('/')
                    .map(|segment| match segment {
                        "**" => Some(Segment::Globstar),
                        _ => glob(segment).map(|g| Segment::Glob(g.compile_matcher())),
                    })
                    .collect::<Option<Vec<_>>>();
                exception_segments.extend(segments);
                let text = if ignore_case {
                    exception.to_lowercase()
                } else {
                    exception.to_owned()
                };
                named.extend(text.split('/').map(str::to_owned));
                continue;
            }
            let when = match rule {
                ExcludeRule::Off => continue,
                ExcludeRule::Always => None,
                ExcludeRule::When(when) => Some(when.clone()),
            };
            if let Some(matcher) = glob(key) {
                patterns.push((matcher.compile_matcher(), when));
            }
        }
        let skipped = VERSION_CONTROL_FOLDERS
            .iter()
            .filter(|folder| !named.iter().any(|name| name == *folder))
            .map(|folder| (*folder).to_owned())
            .collect();
        Self {
            patterns,
            exceptions: exceptions.build().unwrap_or_else(|_| GlobSet::empty()),
            exception_segments,
            skipped,
            ignore_case,
        }
    }

    /// `evaluateExcludeTreeEntry`. `has_sibling` tells whether the item's folder has an item of a
    /// name, for `when`.
    pub fn evaluate(&self, entry: &Entry, has_sibling: impl Fn(&str) -> bool) -> Verdict {
        let matched = entry.parent_excluded
            || self.matches_exclude(entry.path, entry.name, &has_sibling)
            || entry.git_ignored;
        let excluded = matched && !self.is_excepted(entry.path);
        Verdict {
            excluded,
            visited: !excluded || (entry.is_folder && self.could_except_below(entry.path)),
        }
    }

    fn matches_exclude(&self, path: &str, name: &str, has_sibling: &dyn Fn(&str) -> bool) -> bool {
        self.patterns.iter().any(|(matcher, when)| {
            if !matcher.is_match(path) {
                return false;
            }
            match when {
                None => true,
                Some(when) => {
                    // `$(basename)` is the name without its last extension.
                    let stem = name.rfind('.').map_or(name, |dot| &name[..dot]);
                    has_sibling(&when.replace("$(basename)", stem))
                }
            }
        })
    }

    fn in_skipped_folder(&self, path: &str) -> bool {
        path.split('/').any(|segment| {
            let segment = if self.ignore_case {
                segment.to_lowercase()
            } else {
                segment.to_owned()
            };
            self.skipped.contains(&segment)
        })
    }

    /// `isExcepted`: the path or a folder it is in matches an exception.
    fn is_excepted(&self, path: &str) -> bool {
        !self.exceptions.is_empty()
            && !self.in_skipped_folder(path)
            && self.exceptions.is_match(path)
    }

    /// `couldExceptionMatchBeneath`.
    fn could_except_below(&self, folder: &str) -> bool {
        if self.exception_segments.is_empty() || self.in_skipped_folder(folder) {
            return false;
        }
        let parts: Vec<&str> = folder.split('/').filter(|part| !part.is_empty()).collect();
        self.exception_segments
            .iter()
            .any(|segments| prefix_matches(segments, &parts))
    }
}

/// Whether a path below `parts` could match `segments`: `parts` match a beginning of them, with
/// some left over.
fn prefix_matches(segments: &[Segment], parts: &[&str]) -> bool {
    match (segments.first(), parts.first()) {
        (None, _) => false,
        (Some(_), None) => true,
        (Some(Segment::Globstar), Some(_)) => {
            prefix_matches(&segments[1..], parts) || prefix_matches(segments, &parts[1..])
        }
        (Some(Segment::Glob(glob)), Some(part)) => {
            glob.is_match(part) && prefix_matches(&segments[1..], &parts[1..])
        }
    }
}

/// The `.gitignore` files that were read, by the folder they are in.
#[derive(Default)]
pub struct GitIgnores {
    files: HashMap<PathBuf, Gitignore>,
}

impl GitIgnores {
    /// Takes the text of the `.gitignore` in `folder`, or forgets it with `None`.
    pub fn set(&mut self, folder: &Path, text: Option<&str>) {
        let Some(text) = text else {
            self.files.remove(folder);
            return;
        };
        let mut builder = GitignoreBuilder::new(folder);
        for line in text.lines() {
            // A line that does not parse is left out, as git does.
            let _ = builder.add_line(None, line);
        }
        if let Ok(ignore) = builder.build() {
            self.files.insert(folder.to_owned(), ignore);
        }
    }

    /// The `.gitignore` of the deepest folder that says something about the path decides.
    pub fn is_ignored(&self, path: &Path, is_folder: bool) -> bool {
        for folder in path.ancestors().skip(1) {
            if let Some(ignore) = self.files.get(folder) {
                match ignore.matched(path, is_folder) {
                    Match::Ignore(_) => return true,
                    Match::Whitelist(_) => return false,
                    Match::None => {}
                }
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use settings::Settings;

    use super::*;

    fn excludes(json: &str) -> Excludes {
        let settings = Settings::parse(&format!("{{ \"files.exclude\": {json} }}")).unwrap();
        Excludes::new(&settings.files_exclude, true)
    }

    fn entry<'a>(path: &'a str, is_folder: bool, parent_excluded: bool) -> Entry<'a> {
        Entry {
            path,
            name: path.rsplit('/').next().unwrap(),
            is_folder,
            parent_excluded,
            git_ignored: false,
        }
    }

    fn hidden(excludes: &Excludes, path: &str, is_folder: bool) -> bool {
        excludes
            .evaluate(&entry(path, is_folder, false), |_| false)
            .excluded
    }

    #[test]
    fn the_defaults_hide_version_control_folders_at_any_depth() {
        let excludes = excludes("{}");
        assert!(hidden(&excludes, ".git", true));
        assert!(hidden(&excludes, "sub/.git", true));
        assert!(hidden(&excludes, "Thumbs.db", false));
        assert!(
            hidden(&excludes, "THUMBS.DB", false),
            "case is ignored on Windows"
        );
        assert!(!hidden(&excludes, ".github", true));
        assert!(!hidden(&excludes, "src", true));
    }

    #[test]
    fn a_pattern_turned_off_shows_again() {
        let excludes = excludes(r#"{ "**/.git": false }"#);
        assert!(!hidden(&excludes, ".git", true));
    }

    #[test]
    fn a_pattern_without_a_globstar_is_relative_to_the_folder() {
        let excludes = excludes(r#"{ "out": true }"#);
        assert!(hidden(&excludes, "out", true));
        assert!(!hidden(&excludes, "src/out", true));
    }

    #[test]
    fn when_needs_the_sibling() {
        let excludes = excludes(r#"{ "**/*.js": { "when": "$(basename).ts" } }"#);
        let js = entry("src/a.js", false, false);
        assert!(excludes.evaluate(&js, |name| name == "a.ts").excluded);
        assert!(!excludes.evaluate(&js, |name| name == "b.ts").excluded);
    }

    #[test]
    fn an_exception_shows_what_another_pattern_hides_and_the_way_to_it() {
        let excludes = excludes(r#"{ "**/node_modules": true, "!node_modules/@types": true }"#);
        let folder = excludes.evaluate(&entry("node_modules", true, false), |_| false);
        // Hidden, but shown, to lead to the exception.
        assert_eq!(
            folder,
            Verdict {
                excluded: true,
                visited: true
            }
        );
        let other = excludes.evaluate(&entry("node_modules/react", true, true), |_| false);
        assert!(other.excluded && !other.visited);
        let types = excludes.evaluate(&entry("node_modules/@types", true, true), |_| false);
        assert!(!types.excluded);
        let inside = excludes.evaluate(&entry("node_modules/@types/node", true, true), |_| false);
        assert!(!inside.excluded);
    }

    #[test]
    fn exceptions_do_not_look_into_version_control_folders() {
        let excludes = excludes(r#"{ "!**/config": true }"#);
        let config = excludes.evaluate(&entry(".git/config", false, true), |_| false);
        assert!(config.excluded);
        let named = excludes_named();
        let config = named.evaluate(&entry(".git/config", false, true), |_| false);
        assert!(!config.excluded);
    }

    fn excludes_named() -> Excludes {
        excludes(r#"{ "!.git/config": true }"#)
    }

    #[test]
    fn git_ignores_follow_the_deepest_file() {
        let root = Path::new("/r");
        let mut ignores = GitIgnores::default();
        ignores.set(root, Some("target/\n*.log\n"));
        ignores.set(&root.join("keep"), Some("!*.log\n"));
        assert!(ignores.is_ignored(&root.join("target"), true));
        assert!(!ignores.is_ignored(&root.join("target"), false));
        assert!(ignores.is_ignored(&root.join("a.log"), false));
        assert!(!ignores.is_ignored(&root.join("keep/a.log"), false));
        ignores.set(root, None);
        assert!(!ignores.is_ignored(&root.join("a.log"), false));
    }
}
