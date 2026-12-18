//! Everything that touches the workspace goes through the [`Backend`] trait, so the app works the
//! same for local and remote folders. So far it reads and writes files and lists folders, on this
//! machine. Each later phase adds its own calls.

mod local;

use std::path::Path;
use std::pin::Pin;
use std::time::SystemTime;

pub use local::LocalBackend;

/// The answer to a call. Dropping it before it is polled cancels the call.
pub type Reply<T> = Pin<Box<dyn Future<Output = Result<T, FileError>> + Send>>;

/// Where the files are. Never wait for a [`Reply`] on the UI thread: run it in the background.
pub trait Backend: Send + Sync {
    fn read(&self, path: &Path) -> Reply<FileContent>;

    /// Replaces the content of a file, or creates it, with its folder if needed.
    fn write(&self, path: &Path, bytes: Vec<u8>, options: WriteOptions) -> Reply<FileStat>;

    /// What is in a folder, in no order.
    fn list(&self, path: &Path) -> Reply<Vec<DirEntry>>;
}

/// A file or folder in a folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirEntry {
    pub name: String,
    /// A folder, or a link to one.
    pub is_folder: bool,
}

/// Tells two versions of a file apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileStat {
    pub modified: SystemTime,
    pub size: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileContent {
    pub bytes: Vec<u8>,
    pub stat: FileStat,
}

/// What a write may replace.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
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

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WriteOptions {
    pub expected: Expected,
    /// Make a read-only file writable.
    pub unlock: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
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
    /// The write failed after it had started.
    #[error("The file may now be incomplete. {0}")]
    Incomplete(String),
    /// Anything else, in the words of the system.
    #[error("{0}")]
    Other(String),
}
