//! The files of a workspace folder for quick open: listed once on a background thread, kept up
//! to date from the watcher's changes, and scored in parallel for each text typed. Follows VS Code
//! 1.150.0's file search (`src/vs/workbench/services/search/node/ripgrepFileSearch.ts` and
//! `rawSearchService.ts`, MIT, Copyright (c) Microsoft Corporation): hidden files are listed, the
//! ignore files are read as `search.useIgnoreFiles`, `search.useParentIgnoreFiles` and
//! `search.useGlobalIgnoreFiles` say, also outside git repositories (`--no-require-git`), symbolic
//! links are followed with `search.followSymlinks`, and `files.exclude` with `search.exclude` on
//! top leaves out what they match, `when` siblings and `!` exceptions too. The walk is the
//! `ignore` crate's, ripgrep's own. Results are sorted by `fuzzy::compare_item_scores`, at most
//! [`MAX_FILE_RESULTS`].

use std::collections::HashSet;
use std::path::{MAIN_SEPARATOR, Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering as AtomicOrdering};
use std::thread;

use backend::{ChangeKind, FileChange};
use fuzzy::{Item, ItemScore, PreparedQuery, Scorer, compare_item_scores};
use ignore::{WalkBuilder, WalkState};
use settings::{GlobMap, Settings};

use crate::exclude::{Entry, Excludes};

/// `AnythingQuickAccessProvider`'s `maxResults` for files.
pub const MAX_FILE_RESULTS: usize = 512;

/// What the walk reads and leaves out.
#[derive(Debug, Clone, PartialEq)]
pub struct FileSearchOptions {
    /// `files.exclude` with `search.exclude` on top.
    pub excludes: GlobMap,
    pub use_ignore_files: bool,
    pub use_global_ignore_files: bool,
    pub use_parent_ignore_files: bool,
    pub follow_symlinks: bool,
    /// Glob patterns ignore case: on Windows.
    pub ignore_case: bool,
    /// `search.ripgrep.maxThreads`: how many threads walk and search; `None` for one a core.
    pub threads: Option<usize>,
}

impl FileSearchOptions {
    pub fn new(settings: &Settings) -> Self {
        let search = &settings.search;
        Self {
            excludes: settings.files_exclude.merged(&search.exclude),
            use_ignore_files: search.use_ignore_files,
            use_global_ignore_files: search.use_global_ignore_files,
            use_parent_ignore_files: search.use_parent_ignore_files,
            follow_symlinks: search.follow_symlinks,
            ignore_case: cfg!(windows),
            threads: search.max_threads,
        }
    }
}

/// A file: its whole path, where the part below the folder starts, and where its name starts.
#[derive(Debug, Clone, PartialEq, Eq)]
struct IndexedFile {
    path: String,
    relative: usize,
    name: usize,
}

impl IndexedFile {
    fn new(root_length: usize, path: String) -> Self {
        let relative = (root_length + 1).min(path.len());
        let name = path
            .rfind(MAIN_SEPARATOR)
            .map_or(0, |at| at + 1)
            .max(relative);
        Self {
            path,
            relative,
            name,
        }
    }

    fn name(&self) -> &str {
        &self.path[self.name..]
    }

    /// The folder below the workspace folder; `None` for a file directly in it.
    fn folder(&self) -> Option<&str> {
        (self.name > self.relative).then(|| &self.path[self.relative..self.name - 1])
    }

    fn item(&self) -> Item<'_> {
        Item {
            label: self.name(),
            description: self.folder(),
            path: Some(&self.path),
        }
    }
}

/// A file that matched: its path, name and folder, and where they match.
#[derive(Debug, Clone, PartialEq)]
pub struct FileMatch {
    pub path: PathBuf,
    pub label: String,
    pub description: Option<String>,
    pub score: ItemScore,
}

/// The files of a folder.
#[derive(Debug, Clone, Default)]
pub struct FileIndex {
    root: PathBuf,
    root_length: usize,
    /// Sorted by path.
    files: Vec<IndexedFile>,
}

impl FileIndex {
    /// Lists the files of `root`. Stops early, with what it found, once `cancel` is set.
    pub fn build(root: &Path, options: &FileSearchOptions, cancel: &AtomicBool) -> Self {
        let root = &normalized(root);
        let mut index = Self {
            root: root.to_owned(),
            root_length: root.as_os_str().len(),
            files: Vec::new(),
        };
        let found = walk(root, std::slice::from_ref(root), options, cancel);
        index.files = found
            .into_iter()
            .map(|path| IndexedFile::new(index.root_length, path))
            .collect();
        index.files.sort_by(|a, b| a.path.cmp(&b.path));
        index
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn len(&self) -> usize {
        self.files.len()
    }

    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
    }

    /// The files below the folder, `/` between the parts of each, sorted.
    pub fn relative_paths(&self) -> Vec<String> {
        self.files
            .iter()
            .map(|file| file.path[file.relative..].replace(MAIN_SEPARATOR, "/"))
            .collect()
    }

    pub fn contains(&self, path: &Path) -> bool {
        let path = normalized(path);
        let path = path.to_string_lossy();
        self.files
            .binary_search_by(|file| file.path.as_str().cmp(&path))
            .is_ok()
    }

    /// Takes in the watcher's changes: what was deleted goes, and the folders of what was added
    /// or changed are listed again, as the walk would list them. Returns whether a file came or
    /// went.
    pub fn apply_changes(
        &mut self,
        changes: &[FileChange],
        options: &FileSearchOptions,
        cancel: &AtomicBool,
    ) -> bool {
        let mut gone: Vec<PathBuf> = Vec::new();
        let mut list_again: Vec<PathBuf> = Vec::new();
        for change in changes {
            let path = normalized(&change.path);
            // A root that changed: anything in it may have, as after the watcher lost track.
            let is_root = path == self.root;
            if !path.starts_with(&self.root) || is_root && change.kind == ChangeKind::Deleted {
                continue;
            }
            if change.kind != ChangeKind::Deleted {
                list_again.push(path.clone());
            }
            gone.push(path);
        }
        if gone.is_empty() {
            return false;
        }
        let names: Vec<String> = self.files.iter().map(|file| file.path.clone()).collect();
        let removed: HashSet<&str> = names
            .iter()
            .filter(|path| gone.iter().any(|of| Path::new(path).starts_with(of)))
            .map(String::as_str)
            .collect();
        let found = if list_again.is_empty() {
            Vec::new()
        } else {
            walk(&self.root, &list_again, options, cancel)
        };
        self.files
            .retain(|file| !removed.contains(file.path.as_str()));
        for path in found {
            let file = IndexedFile::new(self.root_length, path);
            if let Err(at) = self
                .files
                .binary_search_by(|other| other.path.cmp(&file.path))
            {
                self.files.insert(at, file);
            }
        }
        self.files.len() != names.len()
            || self
                .files
                .iter()
                .zip(&names)
                .any(|(file, name)| file.path != *name)
    }

    /// The files that match the text, best first, at most `max`. The work is shared among
    /// threads; it stops early, with nothing, once `cancel` is set.
    pub fn search(&self, query: &PreparedQuery, max: usize, cancel: &AtomicBool) -> Vec<FileMatch> {
        if query.normalized.is_empty() {
            return Vec::new();
        }
        let threads = thread::available_parallelism()
            .map_or(1, usize::from)
            .clamp(1, 16);
        let chunk = self.files.len().div_ceil(threads).max(1);
        let mut scored: Vec<(usize, ItemScore)> = thread::scope(|scope| {
            let workers: Vec<_> = self
                .files
                .chunks(chunk)
                .enumerate()
                .map(|(part, files)| {
                    scope.spawn(move || {
                        let mut scorer = Scorer::new();
                        let mut found = Vec::new();
                        for (offset, file) in files.iter().enumerate() {
                            if offset % 1024 == 0 && cancel.load(AtomicOrdering::Relaxed) {
                                return Vec::new();
                            }
                            let score = scorer.score_item(&file.item(), query, true);
                            if score.score > 0 {
                                found.push((part * chunk + offset, score));
                            }
                        }
                        found
                    })
                })
                .collect();
            workers
                .into_iter()
                .flat_map(|worker| worker.join().unwrap_or_default())
                .collect()
        });
        if cancel.load(AtomicOrdering::Relaxed) {
            return Vec::new();
        }
        let compare = |(a, score_a): &(usize, ItemScore), (b, score_b): &(usize, ItemScore)| {
            compare_item_scores(
                &self.files[*a].item(),
                &self.files[*b].item(),
                score_a,
                score_b,
                query,
            )
        };
        if scored.len() > max && max > 0 {
            scored.select_nth_unstable_by(max - 1, compare);
            scored.truncate(max);
        }
        scored.sort_by(compare);
        scored.truncate(max);
        scored
            .into_iter()
            .map(|(index, score)| {
                let file = &self.files[index];
                FileMatch {
                    path: PathBuf::from(&file.path),
                    label: file.name().to_owned(),
                    description: file.folder().map(str::to_owned),
                    score,
                }
            })
            .collect()
    }
}

/// The path with the system's separators, as the walk gives paths.
fn normalized(path: &Path) -> PathBuf {
    path.components().collect()
}

/// The files below `root` that are in or below one of `within`, as `FileIndex` keeps them.
fn walk(
    root: &Path,
    within: &[PathBuf],
    options: &FileSearchOptions,
    cancel: &AtomicBool,
) -> Vec<String> {
    let found: Mutex<Vec<String>> = Mutex::new(Vec::new());
    walk_files(root, within, options, cancel, &|path| {
        if let Ok(mut found) = found.lock() {
            found.push(path.to_string_lossy().into_owned());
        }
    });
    found.into_inner().unwrap_or_default()
}

/// Calls `on_file`, on the walk's threads, with each file below `root` that is in or below one of
/// `within` and that the options do not leave out. The walk starts at `root`, so that the ignore
/// files of the folders on the way are read, and goes only toward and into `within`. It stops once
/// `cancel` is set.
pub fn walk_files(
    root: &Path,
    within: &[PathBuf],
    options: &FileSearchOptions,
    cancel: &AtomicBool,
    on_file: &(dyn Fn(&Path) + Sync),
) {
    let excludes = Excludes::new(&options.excludes, options.ignore_case);
    let mut builder = WalkBuilder::new(root);
    builder
        .hidden(false)
        .ignore(options.use_ignore_files)
        .git_ignore(options.use_ignore_files)
        .git_exclude(options.use_ignore_files)
        .git_global(options.use_ignore_files && options.use_global_ignore_files)
        .parents(options.use_ignore_files && options.use_parent_ignore_files)
        .require_git(false)
        .follow_links(options.follow_symlinks)
        .ignore_case_insensitive(options.ignore_case);
    if options.use_ignore_files {
        builder.add_custom_ignore_filename(".rgignore");
    }
    let root_owned = root.to_owned();
    let filter_within: Vec<PathBuf> = within.to_vec();
    // Folders that are excluded but entered for an exception below them: what is in them is
    // excluded too, unless an exception names it.
    let excluded_folders: Mutex<HashSet<PathBuf>> = Mutex::new(HashSet::new());
    builder.filter_entry(move |entry| {
        let path = entry.path();
        if path == root_owned {
            return true;
        }
        // Toward or into one of the paths asked for.
        let on_the_way = filter_within
            .iter()
            .any(|target| target.starts_with(path) || path.starts_with(target));
        if !on_the_way {
            return false;
        }
        let Some(relative) = backend::relative(&root_owned, path) else {
            return false;
        };
        let relative = relative.to_string_lossy().replace('\\', "/");
        let name = entry.file_name().to_string_lossy();
        let is_folder = entry.file_type().is_some_and(|kind| kind.is_dir());
        let verdict = excludes.evaluate(
            &Entry {
                path: &relative,
                name: &name,
                is_folder,
                parent_excluded: path.parent().is_some_and(|parent| {
                    excluded_folders
                        .lock()
                        .is_ok_and(|folders| folders.contains(parent))
                }),
                git_ignored: false,
            },
            |sibling| {
                path.parent()
                    .is_some_and(|folder| folder.join(sibling).exists())
            },
        );
        // A folder that is excluded is still entered when an exception lies below it.
        if is_folder {
            if verdict.excluded
                && verdict.visited
                && let Ok(mut folders) = excluded_folders.lock()
            {
                folders.insert(path.to_owned());
            }
            verdict.visited
        } else {
            !verdict.excluded
        }
    });
    if let Some(threads) = options.threads {
        builder.threads(threads);
    }
    builder.build_parallel().run(|| {
        let within = &within;
        Box::new(move |entry| {
            if cancel.load(AtomicOrdering::Relaxed) {
                return WalkState::Quit;
            }
            let Ok(entry) = entry else {
                return WalkState::Continue;
            };
            let is_file = entry.file_type().is_some_and(|kind| !kind.is_dir());
            if is_file && within.iter().any(|target| entry.path().starts_with(target)) {
                on_file(entry.path());
            }
            WalkState::Continue
        })
    });
}

#[cfg(test)]
mod tests {
    use std::fs;

    use fuzzy::prepare_query;
    use settings::Settings;

    use super::*;

    fn folder(files: &[(&str, &str)]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for (path, text) in files {
            let path = dir.path().join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        dir
    }

    fn options(settings: &str) -> FileSearchOptions {
        FileSearchOptions::new(&Settings::parse(settings).unwrap())
    }

    fn index(dir: &Path, settings: &str) -> FileIndex {
        FileIndex::build(dir, &options(settings), &AtomicBool::new(false))
    }

    fn labels(found: &[FileMatch]) -> Vec<String> {
        found
            .iter()
            .map(|file| match &file.description {
                Some(folder) => format!("{folder}{MAIN_SEPARATOR}{}", file.label),
                None => file.label.clone(),
            })
            .collect()
    }

    #[test]
    fn hidden_files_are_listed_and_excluded_folders_are_not() {
        let dir = folder(&[
            ("src/main.rs", ""),
            (".github/ci.yml", ""),
            ("node_modules/left-pad/index.js", ""),
            (".git/HEAD", ""),
            ("notes.code-search", ""),
        ]);
        let index = index(dir.path(), "{}");
        assert_eq!(index.relative_paths(), [".github/ci.yml", "src/main.rs"]);
    }

    #[test]
    fn gitignore_is_read_without_a_repository_and_only_with_use_ignore_files() {
        let dir = folder(&[
            (".gitignore", "target/\n*.log\n"),
            ("src/lib.rs", ""),
            ("target/debug/app.exe", ""),
            ("build.log", ""),
            (".ignore", "secret.txt\n"),
            ("secret.txt", ""),
        ]);
        assert_eq!(
            index(dir.path(), "{}").relative_paths(),
            [".gitignore", ".ignore", "src/lib.rs"]
        );
        assert_eq!(
            index(dir.path(), r#"{ "search.useIgnoreFiles": false }"#).relative_paths(),
            [
                ".gitignore",
                ".ignore",
                "build.log",
                "secret.txt",
                "src/lib.rs",
                "target/debug/app.exe"
            ]
        );
    }

    #[test]
    fn search_exclude_adds_to_files_exclude_with_when_and_exceptions() {
        let dir = folder(&[
            ("a.ts", ""),
            ("a.js", ""),
            ("b.js", ""),
            ("dist/out.js", ""),
            ("dist/keep/me.txt", ""),
        ]);
        let settings = r#"{
            "files.exclude": { "**/*.js": { "when": "$(basename).ts" } },
            "search.exclude": { "dist": true, "!dist/keep": true }
        }"#;
        assert_eq!(
            index(dir.path(), settings).relative_paths(),
            ["a.ts", "b.js", "dist/keep/me.txt"]
        );
    }

    #[test]
    fn the_name_matches_before_the_folder() {
        let dir = folder(&[
            ("model/user.rs", ""),
            ("src/models.rs", ""),
            ("docs/readme.md", ""),
        ]);
        let index = index(dir.path(), "{}");
        let found = index.search(
            &prepare_query("model"),
            MAX_FILE_RESULTS,
            &AtomicBool::new(false),
        );
        let sep = MAIN_SEPARATOR;
        assert_eq!(
            labels(&found),
            [format!("src{sep}models.rs"), format!("model{sep}user.rs")]
        );
        assert!(!found[0].score.label_match.is_empty());
        assert!(
            found[1].score.label_match.is_empty() && !found[1].score.description_match.is_empty()
        );
    }

    #[test]
    fn at_most_max_results_come_back_best_first() {
        let files: Vec<(String, &str)> = (0..40)
            .map(|n| (format!("f{n:02}/file{n}.txt"), ""))
            .collect();
        let files: Vec<(&str, &str)> = files
            .iter()
            .map(|(path, text)| (path.as_str(), *text))
            .collect();
        let dir = folder(&files);
        let index = index(dir.path(), "{}");
        assert_eq!(index.len(), 40);
        let found = index.search(&prepare_query("file7"), 3, &AtomicBool::new(false));
        assert_eq!(found.len(), 3);
        assert_eq!(found[0].label, "file7.txt");
        let all = index.search(
            &prepare_query("file7"),
            MAX_FILE_RESULTS,
            &AtomicBool::new(false),
        );
        assert_eq!(&all[..3], &found[..]);
    }

    #[test]
    fn an_empty_query_or_a_cancel_finds_nothing() {
        let dir = folder(&[("a.txt", "")]);
        let index = index(dir.path(), "{}");
        assert!(
            index
                .search(&prepare_query(""), 10, &AtomicBool::new(false))
                .is_empty()
        );
        assert!(
            index
                .search(&prepare_query("a"), 10, &AtomicBool::new(true))
                .is_empty()
        );
        let cancelled = FileIndex::build(dir.path(), &options("{}"), &AtomicBool::new(true));
        assert!(cancelled.is_empty());
    }

    #[test]
    fn changes_add_and_remove_files_and_folders() {
        let dir = folder(&[
            ("src/a.rs", ""),
            ("src/old/b.rs", ""),
            (".gitignore", "*.tmp\n"),
        ]);
        let options = options("{}");
        let cancel = AtomicBool::new(false);
        let mut index = FileIndex::build(dir.path(), &options, &cancel);
        fs::remove_dir_all(dir.path().join("src/old")).unwrap();
        fs::create_dir_all(dir.path().join("src/new")).unwrap();
        fs::write(dir.path().join("src/new/c.rs"), "").unwrap();
        fs::write(dir.path().join("src/d.rs"), "").unwrap();
        fs::write(dir.path().join("src/e.tmp"), "").unwrap();
        let change = |path: &str, kind| FileChange {
            path: dir.path().join(path),
            kind,
        };
        let changed = index.apply_changes(
            &[
                change("src/old", ChangeKind::Deleted),
                change("src/new", ChangeKind::Added),
                change("src/d.rs", ChangeKind::Added),
                change("src/e.tmp", ChangeKind::Added),
            ],
            &options,
            &cancel,
        );
        assert!(changed);
        assert_eq!(
            index.relative_paths(),
            [".gitignore", "src/a.rs", "src/d.rs", "src/new/c.rs"]
        );
        assert!(index.contains(&dir.path().join("src/d.rs")));
        let unchanged = index.apply_changes(
            &[change("src/a.rs", ChangeKind::Updated)],
            &options,
            &cancel,
        );
        assert!(!unchanged);
        // The watcher lost track, or has only begun: anything may have changed.
        fs::remove_file(dir.path().join("src/a.rs")).unwrap();
        fs::write(dir.path().join("src/f.rs"), "").unwrap();
        assert!(index.apply_changes(&[change("", ChangeKind::Updated)], &options, &cancel));
        assert_eq!(
            index.relative_paths(),
            [".gitignore", "src/d.rs", "src/f.rs", "src/new/c.rs"]
        );
    }
}
