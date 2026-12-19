//! The explorer's tree: what is listed of the folder, which folders are open, and the rows that
//! makes. Follows VS Code 1.150.0's `ExplorerItem` (`src/vs/workbench/contrib/files/common/
//! explorerModel.ts`): a folder is listed when it opens, and a folder whose only child is a folder
//! lists that one too (`resolveSingleChildDescendants`); and its compressible tree
//! (`ExplorerCompressionDelegate`): with `explorer.compactFolders`, a folder whose only child is a
//! folder shares its row with it, as `a/b`. (MIT, Copyright (c) Microsoft Corporation.)

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use backend::{ChangeKind, DirEntry, FileChange, relative};

use super::exclude::{Entry, Excludes, GitIgnores};
use super::nesting::Nester;
use super::sort::{SortItem, SortOptions, compare};

/// What the rows depend on, besides the tree.
pub struct View<'a> {
    pub sort: SortOptions,
    pub compact: bool,
    /// `explorer.fileNesting.enabled`, with its patterns.
    pub nester: Option<&'a Nester>,
    /// `explorer.fileNesting.expand`.
    pub nest_expand: bool,
    pub excludes: &'a Excludes,
    /// `explorer.excludeGitIgnore`.
    pub git_ignore: bool,
    /// Shown even when excluded, with the folders it is in, as VS Code shows open editors.
    pub open_file: Option<&'a Path>,
}

/// A row of the tree.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    /// The item; for compact folders, the last of them.
    pub path: PathBuf,
    /// The folders that share the row, outermost first, with their names; one item otherwise.
    pub chain: Vec<(PathBuf, String)>,
    /// 1 for what is in the workspace folder.
    pub depth: usize,
    pub is_folder: bool,
    /// A folder, or a file with files nested under it.
    pub expandable: bool,
    pub expanded: bool,
    /// Nested under another file.
    pub nested: bool,
}

impl Row {
    /// The name shown: the names of compact folders with `/` between them.
    pub fn label(&self) -> String {
        let names: Vec<&str> = self.chain.iter().map(|(_, name)| name.as_str()).collect();
        names.join("/")
    }

    pub fn name(&self) -> &str {
        self.chain.last().map_or("", |(_, name)| name.as_str())
    }
}

/// The rows, and the folders that have to be listed for them.
#[derive(Debug, Default)]
pub struct Rows {
    pub rows: Vec<Row>,
    pub wanted: Vec<PathBuf>,
}

pub struct Tree {
    root: PathBuf,
    listings: HashMap<PathBuf, Vec<DirEntry>>,
    /// Open folders. The root is always open.
    expanded: HashSet<PathBuf>,
    /// Files with nests whose state is not `explorer.fileNesting.expand`'s.
    nests_toggled: HashSet<PathBuf>,
    pub ignores: GitIgnores,
}

impl Tree {
    pub fn new(root: PathBuf) -> Self {
        Self {
            expanded: HashSet::from([root.clone()]),
            root,
            listings: HashMap::new(),
            nests_toggled: HashSet::new(),
            ignores: GitIgnores::default(),
        }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn is_listed(&self, folder: &Path) -> bool {
        self.listings.contains_key(folder)
    }

    pub fn set_listing(&mut self, folder: PathBuf, entries: Vec<DirEntry>) {
        self.listings.insert(folder, entries);
    }

    /// What is known of a file or folder.
    pub fn entry(&self, path: &Path) -> Option<&DirEntry> {
        let name = path.file_name()?.to_str()?;
        self.listings
            .get(path.parent()?)?
            .iter()
            .find(|entry| entry.name == name)
    }

    /// Whether a listed folder has an item of this name; without case when `ignore_case`.
    pub fn has_child(&self, folder: &Path, name: &str, ignore_case: bool) -> bool {
        let Some(entries) = self.listings.get(folder) else {
            return false;
        };
        entries.iter().any(|entry| {
            entry.name == name || ignore_case && entry.name.to_lowercase() == name.to_lowercase()
        })
    }

    /// A file or folder was moved: what was open in it stays open where it went.
    pub fn moved(&mut self, from: &Path, to: &Path) {
        let remap = |set: &mut HashSet<PathBuf>| {
            let paths: Vec<PathBuf> = set.iter().cloned().collect();
            for path in paths {
                if let Some(rest) = relative(from, &path) {
                    set.remove(&path);
                    set.insert(to.join(rest));
                }
            }
        };
        remap(&mut self.expanded);
        remap(&mut self.nests_toggled);
    }

    /// Forgets a folder, as one that was deleted: its listing and those below it.
    pub fn forget(&mut self, folder: &Path) {
        self.listings
            .retain(|path, _| relative(folder, path).is_none());
        if folder != self.root {
            self.expanded
                .retain(|path| relative(folder, path).is_none());
        }
    }

    #[cfg(test)]
    pub fn is_expanded(&self, folder: &Path) -> bool {
        self.expanded.contains(folder)
    }

    /// Opens or closes folders, such as those that share a compact row.
    pub fn set_expanded(&mut self, folders: &[PathBuf], expanded: bool) {
        for folder in folders {
            if expanded {
                self.expanded.insert(folder.clone());
            } else if *folder != self.root {
                self.expanded.remove(folder);
            }
        }
    }

    /// Shows or hides the files nested under a file.
    pub fn toggle_nest(&mut self, file: &Path) {
        if !self.nests_toggled.remove(file) {
            self.nests_toggled.insert(file.to_owned());
        }
    }

    /// Closes every folder but the root (`workbench.files.action.collapseExplorerFolders`).
    pub fn collapse_all(&mut self) {
        self.expanded = HashSet::from([self.root.clone()]);
        self.nests_toggled.clear();
    }

    /// Opens the folders `path` is in, so that it shows.
    pub fn reveal(&mut self, path: &Path) {
        let Some(rest) = relative(&self.root, path) else {
            return;
        };
        let mut folder = self.root.clone();
        let parts: Vec<_> = rest.components().collect();
        for part in parts.iter().take(parts.len().saturating_sub(1)) {
            folder.push(part);
            self.expanded.insert(folder.clone());
        }
    }

    /// The open folders below the root, relative to it with `/` between the parts, to keep.
    pub fn expanded_relative(&self) -> Vec<String> {
        let mut folders: Vec<String> = self
            .expanded
            .iter()
            .filter_map(|folder| relative(&self.root, folder))
            .filter(|rest| !rest.as_os_str().is_empty())
            .map(|rest| rest.to_string_lossy().replace('\\', "/"))
            .collect();
        folders.sort();
        folders
    }

    /// Opens the folders kept by [`Tree::expanded_relative`].
    pub fn restore_expanded(&mut self, folders: &[String]) {
        for folder in folders {
            self.expanded.insert(self.root.join(folder));
        }
    }

    /// The folders to list again after changes by other programs. A deleted folder is forgotten
    /// at once; a folder that changed as a whole is listed again with every folder listed in it.
    pub fn apply_changes(&mut self, changes: &[FileChange]) -> Vec<PathBuf> {
        let mut wanted: Vec<PathBuf> = Vec::new();
        let want = |folder: &Path, wanted: &mut Vec<PathBuf>| {
            if !wanted.iter().any(|known| known == folder) {
                wanted.push(folder.to_owned());
            }
        };
        for change in changes {
            if change.kind == ChangeKind::Deleted {
                self.forget(&change.path);
            }
            if change.kind == ChangeKind::Updated && self.is_listed(&change.path) {
                let mut below: Vec<PathBuf> = self
                    .listings
                    .keys()
                    .filter(|folder| relative(&change.path, folder).is_some())
                    .cloned()
                    .collect();
                below.sort();
                for folder in below {
                    want(&folder, &mut wanted);
                }
            }
            if let Some(parent) = change.path.parent()
                && self.is_listed(parent)
            {
                want(parent, &mut wanted);
            }
        }
        wanted
    }

    /// The rows in view, and the folders that have to be listed: open folders not listed yet,
    /// and a folder's only child folder.
    pub fn rows(&self, view: &View) -> Rows {
        let mut rows = Rows::default();
        if !self.is_listed(&self.root) {
            rows.wanted.push(self.root.clone());
        }
        self.add_rows(&self.root, 1, false, view, &mut rows);
        rows
    }

    /// The visible items of a folder, sorted, each with whether it is excluded and its nests.
    fn children<'a>(&'a self, folder: &Path, parent_excluded: bool, view: &View) -> Vec<Child<'a>> {
        let Some(entries) = self.listings.get(folder) else {
            return Vec::new();
        };
        let has_sibling = |name: &str| entries.iter().any(|entry| entry.name == name);
        let mut shown: Vec<Child> = Vec::new();
        for entry in entries {
            let path = folder.join(&entry.name);
            let rest = relative(&self.root, &path)
                .map(|rest| rest.to_string_lossy().replace('\\', "/"))
                .unwrap_or_default();
            let git_ignored = view.git_ignore && self.ignores.is_ignored(&path, entry.is_folder);
            let verdict = view.excludes.evaluate(
                &Entry {
                    path: &rest,
                    name: &entry.name,
                    is_folder: entry.is_folder,
                    parent_excluded,
                    git_ignored,
                },
                has_sibling,
            );
            let leads_to_open = view
                .open_file
                .is_some_and(|open| relative(&path, open).is_some());
            if verdict.visited || leads_to_open {
                shown.push(Child {
                    entry,
                    path,
                    excluded: verdict.excluded,
                    nests: Vec::new(),
                });
            }
        }
        if let Some(nester) = view.nester {
            let files: Vec<String> = shown
                .iter()
                .filter(|child| !child.entry.is_folder)
                .map(|child| child.entry.name.clone())
                .collect();
            let dirname = folder.file_name().map(|name| name.to_string_lossy());
            let nested = nester.nest(&files, dirname.as_deref().unwrap_or(""));
            let mut nests: HashMap<String, Vec<Child>> = HashMap::new();
            let mut tops = Vec::new();
            for child in shown {
                if child.entry.is_folder {
                    tops.push(child);
                    continue;
                }
                match nested.get(&child.entry.name) {
                    Some(_) => tops.push(child),
                    None => {
                        let parent = nested
                            .iter()
                            .find(|(_, children)| children.contains(&child.entry.name))
                            .map(|(parent, _)| parent.clone());
                        if let Some(parent) = parent {
                            nests.entry(parent).or_default().push(child);
                        } else {
                            tops.push(child);
                        }
                    }
                }
            }
            for top in &mut tops {
                if let Some(mut children) = nests.remove(&top.entry.name) {
                    children.sort_by(|a, b| compare(&a.sort_item(), &b.sort_item(), view.sort));
                    top.nests = children;
                }
            }
            shown = tops;
        }
        shown.sort_by(|a, b| compare(&a.sort_item(), &b.sort_item(), view.sort));
        shown
    }

    fn add_rows(
        &self,
        folder: &Path,
        depth: usize,
        parent_excluded: bool,
        view: &View,
        rows: &mut Rows,
    ) {
        for child in self.children(folder, parent_excluded, view) {
            if !child.entry.is_folder {
                let expandable = !child.nests.is_empty();
                let expanded =
                    expandable && (view.nest_expand != self.nests_toggled.contains(&child.path));
                rows.rows.push(Row {
                    chain: vec![(child.path.clone(), child.entry.name.clone())],
                    path: child.path,
                    depth,
                    is_folder: false,
                    expandable,
                    expanded,
                    nested: false,
                });
                if expanded {
                    for nest in child.nests {
                        rows.rows.push(Row {
                            chain: vec![(nest.path.clone(), nest.entry.name.clone())],
                            path: nest.path,
                            depth: depth + 1,
                            is_folder: false,
                            expandable: false,
                            expanded: false,
                            nested: true,
                        });
                    }
                }
                continue;
            }
            // The folders that share this row.
            let mut chain = vec![(child.path.clone(), child.entry.name.clone())];
            let mut last = child.path.clone();
            let mut excluded = child.excluded;
            while let Some(entries) = self.listings.get(&last) {
                let only_folder = match entries.as_slice() {
                    [only] if only.is_folder => only,
                    _ => break,
                };
                let next = last.join(&only_folder.name);
                if !self.is_listed(&next) {
                    rows.wanted.push(next);
                    break;
                }
                if !view.compact {
                    break;
                }
                let visible = self
                    .children(&last, excluded, view)
                    .into_iter()
                    .find(|grandchild| grandchild.path == next);
                let Some(visible) = visible else { break };
                excluded = visible.excluded;
                chain.push((next.clone(), only_folder.name.clone()));
                last = next;
            }
            // The row is open when its first folder is: it may have been opened before the
            // folders after it were known.
            let expanded = self.expanded.contains(&chain[0].0);
            if expanded && !self.is_listed(&last) && !rows.wanted.contains(&last) {
                rows.wanted.push(last.clone());
            }
            rows.rows.push(Row {
                path: last.clone(),
                chain,
                depth,
                is_folder: true,
                expandable: true,
                expanded,
                nested: false,
            });
            if expanded {
                self.add_rows(&last, depth + 1, excluded, view, rows);
            }
        }
    }
}

/// A visible item of a folder.
struct Child<'a> {
    entry: &'a DirEntry,
    path: PathBuf,
    excluded: bool,
    /// The files nested under it, sorted.
    nests: Vec<Child<'a>>,
}

impl Child<'_> {
    fn sort_item(&self) -> SortItem<'_> {
        SortItem {
            name: &self.entry.name,
            is_folder: self.entry.is_folder,
            modified: self.entry.modified,
            has_nests: !self.nests.is_empty(),
        }
    }
}

#[cfg(test)]
mod tests {
    use settings::Settings;

    use super::*;

    fn file(name: &str) -> DirEntry {
        DirEntry {
            name: name.into(),
            is_folder: false,
            modified: None,
        }
    }

    fn folder(name: &str) -> DirEntry {
        DirEntry {
            name: name.into(),
            is_folder: true,
            modified: None,
        }
    }

    fn root() -> PathBuf {
        PathBuf::from(if cfg!(windows) { r"C:\r" } else { "/r" })
    }

    /// root: .git/, src/ (ui/ (views/ (a.rs)), lib.rs), a.ts, a.js, README.md
    fn tree() -> Tree {
        let r = root();
        let mut tree = Tree::new(r.clone());
        tree.set_listing(
            r.clone(),
            vec![
                file("README.md"),
                folder("src"),
                file("a.js"),
                folder(".git"),
                file("a.ts"),
            ],
        );
        tree.set_listing(r.join("src"), vec![folder("ui"), file("lib.rs")]);
        tree.set_listing(r.join("src/ui"), vec![folder("views")]);
        tree.set_listing(r.join("src/ui/views"), vec![file("a.rs")]);
        tree
    }

    struct Options {
        excludes: Excludes,
        nester: Nester,
    }

    fn options() -> Options {
        let settings = Settings::default();
        Options {
            excludes: Excludes::new(&settings.files_exclude, true),
            nester: Nester::new(&settings.explorer.file_nesting.patterns, true),
        }
    }

    fn view(options: &Options) -> View<'_> {
        View {
            sort: SortOptions::default(),
            compact: true,
            nester: None,
            nest_expand: true,
            excludes: &options.excludes,
            git_ignore: false,
            open_file: None,
        }
    }

    fn labels(rows: &Rows) -> Vec<String> {
        rows.rows
            .iter()
            .map(|row| format!("{}{}", "  ".repeat(row.depth - 1), row.label()))
            .collect()
    }

    #[test]
    fn rows_are_sorted_and_hide_what_is_excluded() {
        let options = options();
        let rows = tree().rows(&view(&options));
        assert_eq!(labels(&rows), ["src", "a.js", "a.ts", "README.md"]);
        assert!(rows.wanted.is_empty());
    }

    #[test]
    fn an_open_folder_shows_what_is_in_it_and_compact_folders_share_a_row() {
        let options = options();
        let mut tree = tree();
        tree.set_expanded(&[root().join("src")], true);
        let rows = tree.rows(&view(&options));
        assert_eq!(
            labels(&rows),
            ["src", "  ui/views", "  lib.rs", "a.js", "a.ts", "README.md"]
        );
        let compact = &rows.rows[1];
        assert_eq!(compact.path, root().join("src/ui/views"));
        assert_eq!(compact.chain.len(), 2);
        assert!(!compact.expanded);

        tree.set_expanded(&[root().join("src/ui"), root().join("src/ui/views")], true);
        let rows = tree.rows(&view(&options));
        assert_eq!(labels(&rows)[1..3], ["  ui/views", "    a.rs"]);

        let no_compact = View {
            compact: false,
            ..view(&options)
        };
        let rows = tree.rows(&no_compact);
        assert_eq!(labels(&rows)[1..4], ["  ui", "    views", "      a.rs"]);
    }

    #[test]
    fn open_folders_and_only_child_folders_are_wanted() {
        let options = options();
        let r = root();
        let mut tree = Tree::new(r.clone());
        assert_eq!(tree.rows(&view(&options)).wanted, std::slice::from_ref(&r));
        tree.set_listing(r.clone(), vec![folder("a"), folder("b")]);
        tree.set_listing(r.join("a"), vec![folder("only")]);
        tree.set_expanded(&[r.join("b")], true);
        let wanted = tree.rows(&view(&options)).wanted;
        assert_eq!(wanted, [r.join("a/only"), r.join("b")]);
    }

    #[test]
    fn nested_files_show_under_their_parent() {
        let options = options();
        let nesting = View {
            nester: Some(&options.nester),
            ..view(&options)
        };
        let mut tree = tree();
        let rows = tree.rows(&nesting);
        assert_eq!(labels(&rows), ["src", "a.ts", "  a.js", "README.md"]);
        assert!(rows.rows[1].expandable && rows.rows[1].expanded);
        assert!(rows.rows[2].nested);
        tree.toggle_nest(&root().join("a.ts"));
        assert_eq!(labels(&tree.rows(&nesting)), ["src", "a.ts", "README.md"]);
    }

    #[test]
    fn the_open_file_shows_even_when_excluded() {
        let options = options();
        let mut tree = tree();
        let head = root().join(".git/HEAD");
        tree.set_listing(root().join(".git"), vec![file("HEAD"), file("config")]);
        tree.reveal(&head);
        let shown = View {
            open_file: Some(&head),
            ..view(&options)
        };
        let rows = tree.rows(&shown);
        assert_eq!(labels(&rows)[..2], [".git", "  HEAD"]);
        assert_eq!(rows.rows.len(), 6);
    }

    #[test]
    fn git_ignored_files_hide_with_the_setting() {
        let options = options();
        let mut tree = tree();
        tree.ignores.set(&root(), Some("*.js\n"));
        let ignoring = View {
            git_ignore: true,
            ..view(&options)
        };
        assert_eq!(labels(&tree.rows(&ignoring)), ["src", "a.ts", "README.md"]);
    }

    #[test]
    fn changes_say_which_folders_to_list_again() {
        let r = root();
        let mut tree = tree();
        let change = |path: PathBuf, kind| FileChange { path, kind };
        let wanted = tree.apply_changes(&[
            change(r.join("new.txt"), ChangeKind::Added),
            change(r.join("src/lib.rs"), ChangeKind::Updated),
            change(r.join("elsewhere/x"), ChangeKind::Added),
        ]);
        assert_eq!(wanted, [r.clone(), r.join("src")]);

        tree.set_expanded(&[r.join("src/ui")], true);
        let wanted = tree.apply_changes(&[change(r.join("src/ui"), ChangeKind::Deleted)]);
        assert_eq!(wanted, [r.join("src")]);
        assert!(!tree.is_listed(&r.join("src/ui/views")));
        assert!(!tree.is_expanded(&r.join("src/ui")));

        // The whole folder may have changed.
        let wanted = tree.apply_changes(&[change(r.clone(), ChangeKind::Updated)]);
        assert_eq!(wanted, [r.clone(), r.join("src")]);
    }

    #[test]
    fn expanded_folders_are_kept_relative_to_the_root() {
        let r = root();
        let mut tree = tree();
        tree.reveal(&r.join("src/ui/views/a.rs"));
        assert_eq!(tree.expanded_relative(), ["src", "src/ui", "src/ui/views"]);
        let mut again = Tree::new(r.clone());
        again.restore_expanded(&tree.expanded_relative());
        assert_eq!(again.expanded_relative(), tree.expanded_relative());
    }

    #[test]
    fn folders_open_in_a_moved_folder_stay_open() {
        let r = root();
        let mut tree = tree();
        tree.reveal(&r.join("src/ui/views/a.rs"));
        tree.moved(&r.join("src"), &r.join("lib"));
        assert_eq!(tree.expanded_relative(), ["lib", "lib/ui", "lib/ui/views"]);
        assert!(tree.has_child(&r, "README.MD", true));
        assert!(!tree.has_child(&r, "README.MD", false));
    }
}
