//! Everything that touches the workspace goes through the [`Backend`] trait, so the app works the
//! same for local and remote folders. So far it reads and writes files, on this machine. Each
//! later phase adds its own calls.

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

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WriteOptions {
    /// The file as it was last read or written. If it has changed since, the write fails with
    /// [`FileError::Changed`]. `None` overwrites it.
    pub expected: Option<FileStat>,
    /// Make a read-only file writable.
    pub unlock: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum FileError {
    #[error("The file does not exist.")]
    NotFound,
    #[error("It is a folder.")]
    IsFolder,
    #[error("The file is read-only.")]
    ReadOnly,
    #[error("Another program has changed the file.")]
    Changed,
    /// Anything else, in the words of the system.
    #[error("{0}")]
    Other(String),
}
