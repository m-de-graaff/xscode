//! Watching a folder for changes. Follows VS Code 1.150.0's
//! `src/vs/platform/files/node/watcher/parcel/parcelWatcher.ts`: changes are batched for 75 ms
//! (`FILE_CHANGES_HANDLER_DELAY`), joined as `src/vs/platform/files/common/watcher.ts`'s
//! `EventCoalescer` joins them, and those that match `files.watcherExclude` are dropped. (MIT,
//! Copyright (c) Microsoft Corporation.)

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use globset::{GlobBuilder, GlobSet, GlobSetBuilder};
use notify::event::{EventKind, ModifyKind, RenameMode};
use notify::{RecommendedWatcher, RecursiveMode, Watcher};

use crate::{FileError, relative};

/// `FILE_CHANGES_HANDLER_DELAY`: how long changes are gathered before they are sent.
pub const BATCH_DELAY: Duration = Duration::from_millis(75);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangeKind {
    Added,
    /// The content changed. For a folder: anything in it may have changed, as after the system
    /// lost track of changes.
    Updated,
    Deleted,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileChange {
    pub path: PathBuf,
    pub kind: ChangeKind,
}

/// A folder being watched. Dropping it stops the watching.
pub struct Watch {
    changes: flume::Receiver<Vec<FileChange>>,
    _watcher: Box<dyn Send>,
}

impl Watch {
    /// Waits for the next batch of changes. `None` once the watching has stopped.
    pub async fn next(&self) -> Option<Vec<FileChange>> {
        self.changes.recv_async().await.ok()
    }

    /// Waits for the next batch, for at most `wait`.
    pub fn next_timeout(&self, wait: Duration) -> Option<Vec<FileChange>> {
        self.changes.recv_timeout(wait).ok()
    }

    /// A watch on this machine, with `notify` (`ReadDirectoryChangesW` on Windows).
    pub(crate) fn local(root: &Path, excludes: &[String]) -> Result<Watch, FileError> {
        let excludes = exclude_set(excludes);
        let (raw_sender, raw) = mpsc::channel::<notify::Result<notify::Event>>();
        let mut watcher = RecommendedWatcher::new(raw_sender, notify::Config::default())
            .map_err(|err| FileError::Other(err.to_string()))?;
        watcher
            .watch(root, RecursiveMode::Recursive)
            .map_err(|err| FileError::Other(err.to_string()))?;
        let (sender, changes) = flume::unbounded();
        let root = root.to_owned();
        thread::Builder::new()
            .name("watcher".into())
            .spawn(move || batch(&root, &excludes, &raw, &sender))
            .map_err(|err| FileError::Other(err.to_string()))?;
        Ok(Watch {
            changes,
            _watcher: Box::new(watcher),
        })
    }
}

/// Gathers the system's changes into batches until the watcher or the [`Watch`] is dropped.
fn batch(
    root: &Path,
    excludes: &GlobSet,
    raw: &mpsc::Receiver<notify::Result<notify::Event>>,
    sender: &flume::Sender<Vec<FileChange>>,
) {
    while let Ok(first) = raw.recv() {
        let mut changes = Vec::new();
        add(root, first, &mut changes);
        let end = Instant::now() + BATCH_DELAY;
        while let Some(left) = end.checked_duration_since(Instant::now()) {
            match raw.recv_timeout(left) {
                Ok(event) => add(root, event, &mut changes),
                Err(mpsc::RecvTimeoutError::Timeout) => break,
                Err(mpsc::RecvTimeoutError::Disconnected) => return,
            }
        }
        changes.retain(|change| !excluded(root, excludes, &change.path));
        let changes = coalesce(changes);
        if !changes.is_empty() && sender.send(changes).is_err() {
            return;
        }
    }
}

/// The changes of one event of the system. An error, or a system that lost track, makes the
/// whole folder updated.
fn add(root: &Path, event: notify::Result<notify::Event>, changes: &mut Vec<FileChange>) {
    let event = match event {
        Ok(event) if !event.need_rescan() => event,
        _ => {
            changes.push(FileChange {
                path: root.to_owned(),
                kind: ChangeKind::Updated,
            });
            return;
        }
    };
    let kinds: &[ChangeKind] = match event.kind {
        EventKind::Create(_) => &[ChangeKind::Added],
        EventKind::Remove(_) => &[ChangeKind::Deleted],
        EventKind::Modify(ModifyKind::Name(RenameMode::From)) => &[ChangeKind::Deleted],
        EventKind::Modify(ModifyKind::Name(RenameMode::To)) => &[ChangeKind::Added],
        EventKind::Modify(ModifyKind::Name(RenameMode::Both)) => {
            // The old path, then the new one.
            let mut paths = event.paths.into_iter();
            for (path, kind) in paths.by_ref().zip([ChangeKind::Deleted, ChangeKind::Added]) {
                changes.push(FileChange { path, kind });
            }
            return;
        }
        EventKind::Modify(_) | EventKind::Any | EventKind::Other => &[ChangeKind::Updated],
        EventKind::Access(_) => &[],
    };
    for path in event.paths {
        for &kind in kinds {
            changes.push(FileChange {
                path: path.clone(),
                kind,
            });
        }
    }
}

/// VS Code's glob patterns, matched against the path relative to the root with `/` between its
/// parts. A pattern that does not parse is left out.
fn exclude_set(patterns: &[String]) -> GlobSet {
    let mut set = GlobSetBuilder::new();
    for pattern in patterns {
        let glob = GlobBuilder::new(pattern)
            .literal_separator(true)
            .case_insensitive(cfg!(windows))
            .build();
        if let Ok(glob) = glob {
            set.add(glob);
        }
    }
    set.build().unwrap_or_else(|_| GlobSet::empty())
}

fn excluded(root: &Path, excludes: &GlobSet, path: &Path) -> bool {
    if excludes.is_empty() {
        return false;
    }
    let Some(rest) = relative(root, path) else {
        return false;
    };
    let text = rest.to_string_lossy().replace('\\', "/");
    !text.is_empty() && excludes.is_match(&text)
}

/// `EventCoalescer`: one change per path, the last kind winning, except that an add then a delete
/// is nothing, a delete then an add is an update, and an add then an update stays an add. A delete
/// inside a deleted folder is left out. Deletes come first, the shortest paths first.
pub fn coalesce(changes: Vec<FileChange>) -> Vec<FileChange> {
    let key = |path: &Path| {
        let text = path.to_string_lossy();
        if cfg!(windows) {
            text.to_lowercase()
        } else {
            text.into_owned()
        }
    };
    let mut kept: Vec<Option<FileChange>> = Vec::new();
    let mut index: HashMap<String, usize> = HashMap::new();
    for change in changes {
        let path_key = key(&change.path);
        let Some(&at) = index.get(&path_key) else {
            index.insert(path_key, kept.len());
            kept.push(Some(change));
            continue;
        };
        let Some(existing) = kept[at].as_mut() else {
            index.insert(path_key, kept.len());
            kept.push(Some(change));
            continue;
        };
        if existing.path != change.path && change.kind != ChangeKind::Updated {
            // A rename to another case: both are kept.
            index.insert(path_key, kept.len());
            kept.push(Some(change));
            continue;
        }
        match (existing.kind, change.kind) {
            (ChangeKind::Added, ChangeKind::Deleted) => {
                kept[at] = None;
                index.remove(&path_key);
            }
            (ChangeKind::Deleted, ChangeKind::Added) => existing.kind = ChangeKind::Updated,
            (ChangeKind::Added, ChangeKind::Updated) => {}
            (_, kind) => existing.kind = kind,
        }
    }
    let (mut deleted, others): (Vec<_>, Vec<_>) = kept
        .into_iter()
        .flatten()
        .partition(|change| change.kind == ChangeKind::Deleted);
    deleted.sort_by_key(|change| change.path.as_os_str().len());
    let mut roots: Vec<PathBuf> = Vec::new();
    deleted.retain(|change| {
        if roots
            .iter()
            .any(|root| relative(root, &change.path).is_some())
        {
            return false;
        }
        roots.push(change.path.clone());
        true
    });
    deleted.extend(others);
    deleted
}
