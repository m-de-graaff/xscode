//! Files on this machine. Follows VS Code 1.150.0's
//! `src/vs/platform/files/node/diskFileSystemProvider.ts`, and the check for changes in
//! `src/vs/platform/files/common/fileService.ts`.

use std::fs::{self, File, Metadata, OpenOptions};
use std::io::{self, ErrorKind, Read, Write};
use std::path::{Path, PathBuf};

use crate::{Backend, FileContent, FileError, FileStat, Reply, WriteOptions};

/// Does the work on the thread that polls the [`Reply`].
#[derive(Debug, Clone, Copy, Default)]
pub struct LocalBackend;

impl Backend for LocalBackend {
    fn read(&self, path: &Path) -> Reply<FileContent> {
        let path = path.to_owned();
        Box::pin(async move { read(&path) })
    }

    fn write(&self, path: &Path, bytes: Vec<u8>, options: WriteOptions) -> Reply<FileStat> {
        let path: PathBuf = path.to_owned();
        Box::pin(async move { write(&path, &bytes, options) })
    }
}

impl From<io::Error> for FileError {
    fn from(err: io::Error) -> Self {
        match err.kind() {
            ErrorKind::NotFound => FileError::NotFound,
            ErrorKind::IsADirectory => FileError::IsFolder,
            _ => FileError::Other(err.to_string()),
        }
    }
}

fn stat(metadata: &Metadata) -> io::Result<FileStat> {
    Ok(FileStat {
        modified: metadata.modified()?,
        size: metadata.len(),
    })
}

fn read(path: &Path) -> Result<FileContent, FileError> {
    // Opening a folder fails on Windows, with an error that does not say so.
    if fs::metadata(path)?.is_dir() {
        return Err(FileError::IsFolder);
    }
    let mut file = File::open(path)?;
    // Before reading: a change in the meantime then counts as a change after it.
    let stat = stat(&file.metadata()?)?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    Ok(FileContent { bytes, stat })
}

fn write(path: &Path, bytes: &[u8], options: WriteOptions) -> Result<FileStat, FileError> {
    match fs::metadata(path) {
        Ok(metadata) => {
            if metadata.is_dir() {
                return Err(FileError::IsFolder);
            }
            if let Some(expected) = options.expected
                && has_changed(path, bytes, expected, stat(&metadata)?)
            {
                return Err(FileError::Changed);
            }
            if metadata.permissions().readonly() {
                if !options.unlock {
                    return Err(FileError::ReadOnly);
                }
                make_writable(path, &metadata)?;
            }
        }
        Err(err) if err.kind() == ErrorKind::NotFound => {
            if let Some(folder) = path.parent() {
                fs::create_dir_all(folder)?;
            }
        }
        Err(err) => return Err(err.into()),
    }

    // In place, not through a new file: that keeps permissions, links, the hidden flag and other
    // streams of the file. For the same reason it is emptied after opening it.
    let mut file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)?;
    file.set_len(0)?;
    file.write_all(bytes)?;
    file.sync_data()?;
    // Windows can set the time of the change when the file closes.
    drop(file);
    Ok(stat(&fs::metadata(path)?)?)
}

/// A later time alone is not enough: some file systems change it without a reason. So the size
/// has to differ too, and the content from what is about to be written.
fn has_changed(path: &Path, bytes: &[u8], expected: FileStat, now: FileStat) -> bool {
    if now.modified <= expected.modified || now.size == expected.size {
        return false;
    }
    now.size != bytes.len() as u64 || fs::read(path).map_or(true, |content| content != bytes)
}

fn make_writable(path: &Path, metadata: &Metadata) -> io::Result<()> {
    let mut permissions = metadata.permissions();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        permissions.set_mode(permissions.mode() | 0o200);
    }
    // The lint is about Unix, where this would let everybody write.
    #[cfg(not(unix))]
    #[allow(clippy::permissions_set_readonly_false)]
    permissions.set_readonly(false);
    fs::set_permissions(path, permissions)
}
