//! What was opened before: the folders and files of File > Open Recent, kept for the app
//! (`workspacesHistoryMainService.ts`), the files of a workspace's editor history that quick open
//! lists first (`historyService.ts`), and the commands run from the command palette
//! (`CommandsHistory` of `commandsQuickAccess.ts`), as VS Code 1.150.0 keeps them (MIT, Copyright
//! (c) Microsoft Corporation). The one opened last comes first.

use std::path::{Path, PathBuf};

use backend::wsl::WslPath;
use serde::{Deserialize, Serialize};

/// `MAX_TOTAL_RECENT_ENTRIES`: of folders, and of files.
pub const MAX_RECENT_ENTRIES: usize = 500;

/// `HistoryService.MAX_HISTORY_ITEMS`.
pub const MAX_EDITOR_HISTORY: usize = 200;

/// `COMMON_FILES_FILTER`: files git opens in an editor, which are not worth listing.
const IGNORED_FILES: [&str; 3] = ["COMMIT_EDITMSG", "MERGE_MSG", "git-rebase-todo"];

/// Whether two paths are the same; case is ignored on Windows, but not in a WSL distro, as
/// `extUriBiasedIgnorePathCase`.
pub fn same_path(a: &Path, b: &Path) -> bool {
    if let (Some(a), Some(b)) = (WslPath::parse(a), WslPath::parse(b)) {
        // The name of a distro has no case.
        return a.path == b.path && a.distro.eq_ignore_ascii_case(&b.distro);
    }
    if backend::ignores_case(a) {
        a.as_os_str().eq_ignore_ascii_case(b.as_os_str())
            || a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase()
    } else {
        a == b
    }
}

/// Puts `path` first, taking out the same path further on, and keeps at most `max`.
fn put_first(list: &mut Vec<PathBuf>, path: &Path, max: usize) {
    list.retain(|other| !same_path(other, path));
    list.insert(0, path.to_owned());
    list.truncate(max);
}

fn take_out(list: &mut Vec<PathBuf>, path: &Path) -> bool {
    let before = list.len();
    list.retain(|other| !same_path(other, path));
    list.len() != before
}

/// File > Open Recent's folders and files.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RecentlyOpened {
    pub folders: Vec<PathBuf>,
    pub files: Vec<PathBuf>,
}

impl RecentlyOpened {
    pub fn add_folder(&mut self, folder: &Path) {
        put_first(&mut self.folders, folder, MAX_RECENT_ENTRIES);
    }

    /// Adds a file, unless it is one git opens.
    pub fn add_file(&mut self, file: &Path) {
        let ignored = file
            .file_name()
            .is_some_and(|name| IGNORED_FILES.iter().any(|ignored| name == *ignored));
        if !ignored {
            put_first(&mut self.files, file, MAX_RECENT_ENTRIES);
        }
    }

    /// Takes the path out of both lists. Returns whether it was there.
    pub fn remove(&mut self, path: &Path) -> bool {
        let folder = take_out(&mut self.folders, path);
        take_out(&mut self.files, path) || folder
    }

    pub fn clear(&mut self) {
        self.folders.clear();
        self.files.clear();
    }
}

/// The files a workspace opened in editors, for quick open.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct EditorHistory {
    pub entries: Vec<PathBuf>,
}

impl EditorHistory {
    pub fn add(&mut self, file: &Path) {
        put_first(&mut self.entries, file, MAX_EDITOR_HISTORY);
    }

    /// Takes out the file, or what is in a folder. Returns whether anything went.
    pub fn remove(&mut self, path: &Path) -> bool {
        let before = self.entries.len();
        self.entries
            .retain(|entry| !same_path(entry, path) && !entry.starts_with(path));
        self.entries.len() != before
    }

    /// The file moved: the entry, or what was in a folder, takes the new path.
    pub fn rename(&mut self, from: &Path, to: &Path) {
        for entry in &mut self.entries {
            if same_path(entry, from) {
                *entry = to.to_owned();
            } else if let Ok(rest) = entry.strip_prefix(from) {
                *entry = to.join(rest);
            }
        }
    }
}

/// The commands run from the command palette: each with the count it was run at, as
/// `LRUCache<string, number>` keeps them, the one run last first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CommandHistory {
    entries: Vec<(String, u64)>,
    counter: u64,
}

impl Default for CommandHistory {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
            counter: 1,
        }
    }
}

impl CommandHistory {
    /// `push`: the command was run. Keeps at most `limit`, `workbench.commandPalette.history`.
    pub fn push(&mut self, id: &str, limit: usize) {
        self.entries.retain(|(other, _)| other != id);
        self.entries.insert(0, (id.to_owned(), self.counter));
        self.counter += 1;
        self.entries.truncate(limit);
    }

    /// `peek`: when the command was last run, higher being later; `None` if it is not kept.
    pub fn peek(&self, id: &str) -> Option<u64> {
        self.entries
            .iter()
            .find(|(other, _)| other == id)
            .map(|(_, count)| *count)
    }

    pub fn remove(&mut self, id: &str) {
        self.entries.retain(|(other, _)| other != id);
    }

    /// A new `workbench.commandPalette.history`.
    pub fn set_limit(&mut self, limit: usize) {
        self.entries.truncate(limit);
    }

    /// The commands kept, the one run last first.
    pub fn ids(&self) -> impl Iterator<Item = &str> {
        self.entries.iter().map(|(id, _)| id.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{StateStore, WorkspaceId};

    fn paths(list: &[PathBuf]) -> Vec<String> {
        list.iter()
            .map(|path| path.to_string_lossy().replace('\\', "/"))
            .collect()
    }

    #[test]
    #[cfg(windows)]
    fn case_counts_in_a_distro() {
        let same = |a: &str, b: &str| same_path(Path::new(a), Path::new(b));
        assert!(same(r"C:\Dev\a", r"c:\dev\A"));
        let root = r"\\wsl.localhost\Ubuntu\home\me";
        assert!(same(root, root));
        assert!(!same(root, r"\\wsl.localhost\Ubuntu\home\Me"));
        assert!(same(root, r"\\WSL$\ubuntu\home\me"));
    }

    #[test]
    fn the_one_opened_last_comes_first_and_only_once() {
        let mut recent = RecentlyOpened::default();
        recent.add_folder(Path::new("/a"));
        recent.add_folder(Path::new("/b"));
        recent.add_folder(Path::new("/a"));
        recent.add_file(Path::new("/a/x.rs"));
        recent.add_file(Path::new("/b/y.rs"));
        assert_eq!(paths(&recent.folders), ["/a", "/b"]);
        assert_eq!(paths(&recent.files), ["/b/y.rs", "/a/x.rs"]);
        assert!(recent.remove(Path::new("/a/x.rs")));
        assert!(!recent.remove(Path::new("/a/x.rs")));
        assert_eq!(paths(&recent.files), ["/b/y.rs"]);
        recent.clear();
        assert_eq!(recent, RecentlyOpened::default());
    }

    #[test]
    fn files_git_opens_are_not_kept() {
        let mut recent = RecentlyOpened::default();
        recent.add_file(Path::new("/repo/.git/COMMIT_EDITMSG"));
        recent.add_file(Path::new("/repo/.git/rebase-merge/git-rebase-todo"));
        assert!(recent.files.is_empty());
    }

    #[test]
    fn at_most_500_folders_and_200_history_entries_are_kept() {
        let mut recent = RecentlyOpened::default();
        let mut history = EditorHistory::default();
        for n in 0..600 {
            recent.add_folder(&PathBuf::from(format!("/f{n}")));
            history.add(&PathBuf::from(format!("/f{n}.rs")));
        }
        assert_eq!(recent.folders.len(), MAX_RECENT_ENTRIES);
        assert_eq!(recent.folders[0], PathBuf::from("/f599"));
        assert_eq!(history.entries.len(), MAX_EDITOR_HISTORY);
        assert_eq!(history.entries[0], PathBuf::from("/f599.rs"));
    }

    #[cfg(windows)]
    #[test]
    fn on_windows_case_does_not_make_another_path() {
        let mut recent = RecentlyOpened::default();
        recent.add_folder(Path::new(r"D:\Dev\App"));
        recent.add_folder(Path::new(r"d:\dev\app"));
        assert_eq!(recent.folders, [PathBuf::from(r"d:\dev\app")]);
    }

    #[test]
    fn history_follows_deletes_and_renames_of_folders() {
        let mut history = EditorHistory::default();
        history.add(Path::new("/w/src/a.rs"));
        history.add(Path::new("/w/src/b.rs"));
        history.add(Path::new("/w/c.rs"));
        history.rename(Path::new("/w/src"), Path::new("/w/lib"));
        assert_eq!(
            paths(&history.entries),
            ["/w/c.rs", "/w/lib/b.rs", "/w/lib/a.rs"]
        );
        assert!(history.remove(Path::new("/w/lib")));
        assert_eq!(paths(&history.entries), ["/w/c.rs"]);
    }

    #[test]
    fn commands_are_counted_and_kept_up_to_the_limit() {
        let mut commands = CommandHistory::default();
        commands.push("a", 2);
        commands.push("b", 2);
        commands.push("a", 2);
        assert_eq!(commands.peek("a"), Some(3));
        assert_eq!(commands.peek("b"), Some(2));
        commands.push("c", 2);
        assert_eq!(commands.ids().collect::<Vec<_>>(), ["c", "a"]);
        assert_eq!(commands.peek("b"), None);
        commands.remove("c");
        commands.set_limit(0);
        assert_eq!(commands.ids().count(), 0);
        commands.push("d", 0);
        assert_eq!(commands.peek("d"), None);
    }

    #[test]
    fn the_store_keeps_them_across_restarts() {
        let tmp = tempfile::tempdir().unwrap();
        let id = WorkspaceId::for_folder_path("/w", None);
        let mut recent = RecentlyOpened::default();
        recent.add_folder(Path::new("/w"));
        let mut history = EditorHistory::default();
        history.add(Path::new("/w/a.rs"));
        let mut empty_window = EditorHistory::default();
        empty_window.add(Path::new("/elsewhere/b.rs"));
        let mut commands = CommandHistory::default();
        commands.push("workbench.action.files.save", 50);
        {
            let store = StateStore::open(tmp.path()).unwrap();
            assert_eq!(
                store.load_recently_opened().unwrap(),
                RecentlyOpened::default()
            );
            assert_eq!(
                store.load_editor_history(Some(&id)).unwrap(),
                EditorHistory::default()
            );
            assert_eq!(
                store.load_command_history().unwrap(),
                CommandHistory::default()
            );
            store.save_recently_opened(&recent).unwrap();
            store.save_editor_history(Some(&id), &history).unwrap();
            store.save_editor_history(None, &empty_window).unwrap();
            store.save_command_history(&commands).unwrap();
        }
        let store = StateStore::open(tmp.path()).unwrap();
        assert_eq!(store.load_recently_opened().unwrap(), recent);
        assert_eq!(store.load_editor_history(Some(&id)).unwrap(), history);
        assert_eq!(store.load_editor_history(None).unwrap(), empty_window);
        assert_eq!(store.load_command_history().unwrap(), commands);
    }
}
