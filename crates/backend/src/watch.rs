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
use notify::{ErrorKind, EventKindMask, RecommendedWatcher, Watcher};
use serde::{Deserialize, Serialize};

#[cfg_attr(target_os = "linux", path = "watch/each_folder.rs")]
#[cfg_attr(not(target_os = "linux"), path = "watch/whole_tree.rs")]
mod folders;

use folders::Folders;

use crate::{FileError, relative};

/// `FILE_CHANGES_HANDLER_DELAY`: how long changes are gathered before they are sent.
pub const BATCH_DELAY: Duration = Duration::from_millis(75);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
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

/// A batch of changes, or why a part of the folder is not watched.
pub type Changes = Result<Vec<FileChange>, FileError>;

/// A folder being watched. Dropping it stops the watching.
pub struct Watch {
    changes: flume::Receiver<Changes>,
    _watcher: Box<dyn Send + Sync>,
}

impl Watch {
    /// The watching goes on until `watcher` is dropped.
    pub fn new(changes: flume::Receiver<Changes>, watcher: impl Send + Sync + 'static) -> Self {
        Watch {
            changes,
            _watcher: Box::new(watcher),
        }
    }

    /// Waits for the next batch of changes. An error says that a part of the folder is not watched,
    /// and the changes of the rest still come. `None` once the watching has stopped.
    pub async fn next(&self) -> Option<Changes> {
        self.changes.recv_async().await.ok()
    }

    /// Waits for the next batch, for at most `wait`.
    pub fn next_timeout(&self, wait: Duration) -> Option<Changes> {
        self.changes.recv_timeout(wait).ok()
    }

    /// A watch on this machine, with `notify`: `ReadDirectoryChangesW` on Windows, and inotify on
    /// Linux, where it takes as long as going through the folders.
    pub(crate) fn local(root: &Path, excludes: &[String]) -> Result<Watch, FileError> {
        let excludes = exclude_set(excludes);
        let (raw_sender, raw) = mpsc::channel::<notify::Result<notify::Event>>();
        // Without the files that are only opened or read.
        let config = notify::Config::default().with_event_kinds(EventKindMask::CORE);
        let watcher = RecommendedWatcher::new(raw_sender, config).map_err(watch_error)?;
        let (sender, changes) = flume::unbounded();
        let (mut folders, watcher) = Folders::new(root, excludes, watcher)?;
        thread::Builder::new()
            .name("watcher".into())
            .spawn(move || batch(&mut folders, &raw, &sender))
            .map_err(|err| FileError::Other(err.to_string()))?;
        Ok(Watch::new(changes, watcher))
    }
}

fn watch_error(error: notify::Error) -> FileError {
    match error.kind {
        ErrorKind::MaxFilesWatch => FileError::WatchLimit,
        ErrorKind::PathNotFound => FileError::NotFound,
        _ => FileError::Other(error.to_string()),
    }
}

/// Gathers the system's changes into batches until the watcher or the [`Watch`] is dropped.
fn batch(
    folders: &mut Folders,
    raw: &mpsc::Receiver<notify::Result<notify::Event>>,
    sender: &flume::Sender<Changes>,
) {
    loop {
        if let Some(problem) = folders.problem()
            && sender.send(Err(problem)).is_err()
        {
            return;
        }
        let Ok(first) = raw.recv() else { return };
        let mut changes = Vec::new();
        add(folders.root(), first, &mut changes);
        let end = Instant::now() + BATCH_DELAY;
        while let Some(left) = end.checked_duration_since(Instant::now()) {
            match raw.recv_timeout(left) {
                Ok(event) => add(folders.root(), event, &mut changes),
                Err(mpsc::RecvTimeoutError::Timeout) => break,
                Err(mpsc::RecvTimeoutError::Disconnected) => return,
            }
        }
        folders.follow(&mut changes);
        changes.retain(|change| !excluded(folders.root(), folders.excludes(), &change.path));
        let changes = coalesce(changes);
        if !changes.is_empty() && sender.send(Ok(changes)).is_err() {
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
    let patterns = patterns.iter().map(String::as_str);
    for pattern in patterns.chain(folders::NEVER) {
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
