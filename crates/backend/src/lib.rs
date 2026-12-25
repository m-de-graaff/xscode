//! Everything that touches the workspace goes through the [`Backend`] trait, so the app works the
//! same for local and remote folders. So far it reads, writes, makes, moves, copies and deletes
//! files and folders, lists folders and watches them, on this machine. Each later phase adds its
//! own calls.

mod local;
mod places;
pub mod protocol;
pub mod remote;
mod time;
mod watch;
pub mod wsl;

use std::path::{Component, Path, PathBuf};
use std::pin::Pin;
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

pub use local::LocalBackend;
pub use places::Places;
pub use remote::RemoteBackend;
pub use watch::{ChangeKind, Changes, FileChange, Watch, coalesce};

/// The answer to a call. Dropping it before it is polled cancels the call.
pub type Reply<T> = Pin<Box<dyn Future<Output = Result<T, FileError>> + Send>>;

/// Where the files are. Never wait for a [`Reply`] on the UI thread: run it in the background.
pub trait Backend: Send + Sync {
    fn read(&self, path: &Path) -> Reply<FileContent>;

    /// Replaces the content of a file, or creates it, with its folder if needed.
    fn write(&self, path: &Path, bytes: Vec<u8>, options: WriteOptions) -> Reply<FileStat>;

    /// What is in a folder, in no order.
    fn list(&self, path: &Path) -> Reply<Vec<DirEntry>>;

    /// What is at a path.
    fn stat(&self, path: &Path) -> Reply<Stat>;

    /// Makes a folder, with the folders it is in. Fails with [`FileError::Exists`] when there is
    /// a file or folder at `path`.
    fn create_folder(&self, path: &Path) -> Reply<()>;

    /// Moves or renames a file or folder. What is at `to` is replaced only with `overwrite`;
    /// otherwise the move fails with [`FileError::Exists`]. A change of case only is a rename.
    fn rename(&self, from: &Path, to: &Path, overwrite: bool) -> Reply<()>;

    /// Copies a file, or a folder with what is in it. What is at `to` is replaced only with
    /// `overwrite`, and a folder is replaced whole.
    fn copy(&self, from: &Path, to: &Path, overwrite: bool) -> Reply<()>;

    /// Deletes a file, or a folder with what is in it: to the recycle bin with `to_trash`, for good
    /// otherwise. A recycle bin that fails gives [`FileError::NoTrash`].
    fn delete(&self, path: &Path, to_trash: bool) -> Reply<()>;

    /// Whether what is at `path` can go to the recycle bin.
    fn has_trash(&self, path: &Path) -> bool;

    /// Starts watching a folder and everything in it. The changes come in batches, at most
    /// [`watch::BATCH_DELAY`] after the first change of each. Paths that match one of `excludes`,
    /// VS Code's `files.watcherExclude` glob patterns relative to `root`, are left out. Dropping the
    /// [`Watch`] stops it.
    fn watch(&self, root: &Path, excludes: &[String]) -> Result<Watch, FileError>;
}

/// What is at a path.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stat {
    /// A folder, or a link to one.
    pub is_folder: bool,
    #[serde(with = "time")]
    pub modified: SystemTime,
    pub size: u64,
}

/// Whether names at this path that differ only in case are the same: on Windows, but not in a WSL
/// distro.
pub fn ignores_case(path: &Path) -> bool {
    cfg!(windows) && wsl::WslPath::parse(path).is_none()
}

/// The path of `child` below `parent`, or `None` when it is not below it. Case is ignored where the
/// file system does ([`ignores_case`]).
pub fn relative(parent: &Path, child: &Path) -> Option<PathBuf> {
    if let Ok(rest) = child.strip_prefix(parent) {
        return Some(rest.to_owned());
    }
    if !cfg!(windows) {
        return None;
    }
    let ignores_case = ignores_case(parent);
    let (mut parents, mut children) = (parent.components(), child.components());
    for part in parents.by_ref() {
        let other = children.next()?;
        // The name of a distro has no case either.
        let same = if ignores_case || matches!(part, Component::Prefix(_)) {
            part.as_os_str()
                .to_string_lossy()
                .eq_ignore_ascii_case(&other.as_os_str().to_string_lossy())
        } else {
            part == other
        };
        if !same {
            return None;
        }
    }
    Some(children.as_path().to_owned())
}

/// A file or folder in a folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DirEntry {
    pub name: String,
    /// A folder, or a link to one.
    pub is_folder: bool,
    /// When it last changed, for `explorer.sortOrder` `modified`. `None` when that is not known.
    #[serde(with = "time::option")]
    pub modified: Option<SystemTime>,
}

/// Tells two versions of a file apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileStat {
    #[serde(with = "time")]
    pub modified: SystemTime,
    pub size: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileContent {
    pub bytes: Vec<u8>,
    pub stat: FileStat,
}

/// What a write may replace.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Expected {
    /// Whatever is there.
    #[default]
    Anything,
    /// No file. If there is one, the write fails with [`FileError::Exists`].
    Missing,
    /// The file as it was last read or written. If it has changed since, the write fails with
    /// [`FileError::Changed`].
    Same(FileStat),
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WriteOptions {
    pub expected: Expected,
    /// Make a read-only file writable.
    pub unlock: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error, Serialize, Deserialize)]
pub enum FileError {
    #[error("The file does not exist.")]
    NotFound,
    #[error("It is a folder.")]
    IsFolder,
    #[error("It is not a folder.")]
    NotFolder,
    #[error("The file is read-only.")]
    ReadOnly,
    #[error("Another program has changed the file.")]
    Changed,
    #[error("Another program has created the file.")]
    Exists,
    /// A folder was to be moved or copied into itself.
    #[error("A folder cannot be moved or copied into itself.")]
    IntoItself,
    /// The recycle bin could not take it, in the words of the system.
    #[error("{0}")]
    NoTrash(String),
    /// The write failed after it had started.
    #[error("The file may now be incomplete. {0}")]
    Incomplete(String),
    /// The system watches as many folders as it may. The folders after that are not watched.
    #[error("The system has reached its limit of folders to watch.")]
    WatchLimit,
    /// There is no connection to the system that has the file, and why.
    #[error("{0}")]
    NoConnection(String),
    /// Anything else, in the words of the system.
    #[error("{0}")]
    Other(String),
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn case_counts_in_a_distro_only() {
        let below = |parent: &str, child: &str| relative(Path::new(parent), Path::new(child));
        assert_eq!(below(r"C:\Dev", r"c:\dev\A.rs"), Some("A.rs".into()));
        let root = r"\\wsl.localhost\Ubuntu\home\me";
        assert_eq!(
            below(root, r"\\WSL.localhost\ubuntu\home\me\A.rs"),
            Some("A.rs".into())
        );
        assert_eq!(below(root, r"\\wsl.localhost\Ubuntu\home\Me\A.rs"), None);
        assert!(ignores_case(Path::new(r"C:\dev")));
        assert!(!ignores_case(Path::new(root)));
    }
}
