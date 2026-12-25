//! The folders that are watched on Linux, where inotify watches one folder at a time. `notify` could
//! go through them, but not leave any out, and a `node_modules` can have more folders than the
//! system lets a user watch. So this goes through them: a folder whose content is excluded is not
//! watched, and neither is what is in it.

use std::collections::BTreeSet;
use std::fs;
use std::ops::Bound;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError, Weak};

use globset::GlobSet;
use notify::{ErrorKind, RecommendedWatcher, RecursiveMode, Watcher};

use super::{excluded, watch_error};
use crate::{ChangeKind, FileChange, FileError};

/// What is not watched whatever the settings say: what is in the packages of `node_modules` and in
/// the folders of cargo's `target`. The packages and folders themselves are.
pub const NEVER: [&str; 2] = ["**/node_modules/*/**", "**/target/*/**"];

pub struct Folders {
    root: PathBuf,
    excludes: GlobSet,
    /// Gone when the [`crate::Watch`] is dropped.
    watcher: Weak<Mutex<RecommendedWatcher>>,
    watched: BTreeSet<PathBuf>,
    problem: Option<FileError>,
    /// The limit was reached, and that was said.
    at_limit: bool,
}

impl Folders {
    /// Also gives what keeps the watching going.
    pub fn new(
        root: &Path,
        excludes: GlobSet,
        watcher: RecommendedWatcher,
    ) -> Result<(Self, Arc<Mutex<RecommendedWatcher>>), FileError> {
        if !fs::metadata(root)?.is_dir() {
            return Err(FileError::NotFolder);
        }
        let watcher = Arc::new(Mutex::new(watcher));
        let mut folders = Folders {
            root: root.to_owned(),
            excludes,
            watcher: Arc::downgrade(&watcher),
            watched: BTreeSet::new(),
            problem: None,
            at_limit: false,
        };
        folders.add(root, None);
        Ok((folders, watcher))
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn excludes(&self) -> &GlobSet {
        &self.excludes
    }

    /// What went wrong since the last call.
    pub fn problem(&mut self) -> Option<FileError> {
        self.problem.take()
    }

    /// Watches the folders that came, and no longer those that went. What is in a new folder may
    /// have come before the folder was watched, so it is added to the changes.
    pub fn follow(&mut self, changes: &mut Vec<FileChange>) {
        let mut found = Vec::new();
        for change in &*changes {
            match change.kind {
                ChangeKind::Deleted => self.remove(&change.path),
                ChangeKind::Added => self.add(&change.path, Some(&mut found)),
                // The system lost track: there may be folders that it did not tell of, also in the
                // place of one that is watched. Watching one twice is watching it once.
                ChangeKind::Updated if change.path == self.root => {
                    self.watched.clear();
                    self.add(&change.path, None);
                }
                ChangeKind::Updated => {}
            }
        }
        changes.append(&mut found);
    }

    /// Watches a folder and those in it. What is in them goes to `found`. A path that is not a
    /// folder is left alone.
    fn add(&mut self, path: &Path, mut found: Option<&mut Vec<FileChange>>) {
        let Some(watcher) = self.watcher.upgrade() else {
            return;
        };
        let mut watcher = watcher.lock().unwrap_or_else(PoisonError::into_inner);
        let mut folders = vec![path.to_owned()];
        while let Some(folder) = folders.pop() {
            if self.is_left_out(&folder) {
                continue;
            }
            // Not what a link points to, which can be anywhere, or the folder it is in.
            let is_folder = fs::symlink_metadata(&folder).is_ok_and(|it| it.is_dir());
            if !is_folder && folder != self.root {
                continue;
            }
            if !self.watched.contains(&folder) {
                match watcher.watch(&folder, RecursiveMode::NonRecursive) {
                    Ok(()) => {
                        self.watched.insert(folder.clone());
                        self.at_limit = false;
                    }
                    Err(error) if matches!(error.kind, ErrorKind::MaxFilesWatch) => {
                        // Each folder after this one would fail as well.
                        if !self.at_limit {
                            self.problem = Some(watch_error(error));
                        }
                        self.at_limit = true;
                        return;
                    }
                    // It is gone, or not for this user to read.
                    Err(_) => continue,
                }
            }
            // After it is watched, so that nothing is missed in between.
            let Ok(entries) = fs::read_dir(&folder) else {
                continue;
            };
            for entry in entries.flatten() {
                if let Some(found) = &mut found {
                    found.push(FileChange {
                        path: entry.path(),
                        kind: ChangeKind::Added,
                    });
                }
                if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                    folders.push(entry.path());
                }
            }
        }
    }

    /// Whether what is in a folder is excluded, as `**/a/**` does with everything in `a`.
    fn is_left_out(&self, folder: &Path) -> bool {
        folder != self.root
            && (excluded(&self.root, &self.excludes, folder)
                || excluded(&self.root, &self.excludes, &folder.join("\u{1}")))
    }

    /// `notify` has already stopped watching a folder that went, and those in it. One that comes in
    /// its place is watched again.
    fn remove(&mut self, path: &Path) {
        let from = (Bound::Included(path), Bound::Unbounded);
        let gone: Vec<PathBuf> = self
            .watched
            .range::<Path, _>(from)
            .take_while(|folder| folder.starts_with(path))
            .cloned()
            .collect();
        for folder in gone {
            self.watched.remove(&folder);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::MetadataExt;

    use super::*;

    #[test]
    fn a_folder_made_again_while_the_system_lost_track_is_watched() {
        let dir = tempfile::tempdir().unwrap();
        let (root, folder) = (dir.path(), dir.path().join("gen"));
        fs::create_dir(&folder).unwrap();
        let watcher = notify::recommended_watcher(|_| {}).unwrap();
        let (mut folders, _watcher) = Folders::new(root, GlobSet::empty(), watcher).unwrap();
        fs::rename(&folder, root.join("before")).unwrap();
        fs::create_dir(&folder).unwrap();
        folders.follow(&mut vec![FileChange {
            path: root.to_owned(),
            kind: ChangeKind::Updated,
        }]);
        let inode = format!(" ino:{:x} ", fs::metadata(&folder).unwrap().ino());
        let watched = fs::read_dir("/proc/self/fdinfo")
            .unwrap()
            .filter_map(|entry| fs::read_to_string(entry.unwrap().path()).ok())
            .any(|info| info.contains(&inode));
        assert!(watched);
    }
}
