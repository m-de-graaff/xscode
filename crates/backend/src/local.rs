//! Files on this machine. Follows VS Code 1.150.0's
//! `src/vs/platform/files/node/diskFileSystemProvider.ts`, and the check for changes in
//! `src/vs/platform/files/common/fileService.ts`.

use std::fs::{self, File, Metadata, OpenOptions};
use std::io::{self, ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::watch::Watch;
use crate::{
    Backend, DirEntry, Expected, FileContent, FileError, FileStat, Reply, Stat, WriteOptions,
    relative,
};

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

    fn list(&self, path: &Path) -> Reply<Vec<DirEntry>> {
        let path = path.to_owned();
        Box::pin(async move { list(&path) })
    }

    fn stat(&self, path: &Path) -> Reply<Stat> {
        let path = path.to_owned();
        Box::pin(async move {
            let metadata = fs::metadata(&path)?;
            Ok(Stat {
                is_folder: metadata.is_dir(),
                modified: metadata.modified()?,
                size: metadata.len(),
            })
        })
    }

    fn create_folder(&self, path: &Path) -> Reply<()> {
        let path = path.to_owned();
        Box::pin(async move {
            if fs::symlink_metadata(&path).is_ok() {
                return Err(FileError::Exists);
            }
            fs::create_dir_all(&path)?;
            Ok(())
        })
    }

    fn rename(&self, from: &Path, to: &Path, overwrite: bool) -> Reply<()> {
        let (from, to) = (from.to_owned(), to.to_owned());
        Box::pin(async move { rename(&from, &to, overwrite) })
    }

    fn copy(&self, from: &Path, to: &Path, overwrite: bool) -> Reply<()> {
        let (from, to) = (from.to_owned(), to.to_owned());
        Box::pin(async move { copy(&from, &to, overwrite) })
    }

    fn delete(&self, path: &Path, to_trash: bool) -> Reply<()> {
        let path = path.to_owned();
        Box::pin(async move { delete(&path, to_trash) })
    }

    fn has_trash(&self, _: &Path) -> bool {
        true
    }

    fn watch(&self, root: &Path, excludes: &[String]) -> Result<Watch, FileError> {
        Watch::local(root, excludes)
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
    let metadata = fs::metadata(path)?;
    if metadata.is_dir() {
        return Err(FileError::IsFolder);
    }
    // `/dev/zero` never ends, and a pipe may never begin.
    if !metadata.is_file() {
        return Err(FileError::Other("It is not a regular file.".into()));
    }
    let mut file = File::open(path)?;
    // Before reading: a change in the meantime then counts as a change after it.
    let stat = stat(&file.metadata()?)?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    Ok(FileContent { bytes, stat })
}

/// As `diskFileSystemProvider.ts`'s `readdir`: a link is what it points to, and a link that
/// points nowhere is a file. An entry that cannot be read is left out, as one without permission.
fn list(path: &Path) -> Result<Vec<DirEntry>, FileError> {
    if !fs::metadata(path)?.is_dir() {
        return Err(FileError::NotFolder);
    }
    let mut entries = Vec::new();
    for entry in fs::read_dir(path)? {
        let Ok(entry) = entry else { continue };
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        let is_folder = match kind {
            kind if kind.is_symlink() => fs::metadata(entry.path()).is_ok_and(|m| m.is_dir()),
            kind => kind.is_dir(),
        };
        // On Windows the time comes with the listing, at no cost.
        let modified = entry.metadata().and_then(|m| m.modified()).ok();
        entries.push(DirEntry {
            name: entry.file_name().to_string_lossy().into_owned(),
            is_folder,
            modified,
        });
    }
    Ok(entries)
}

/// As `diskFileSystemProvider.ts`'s `rename` with the checks of `fileService.ts`'s
/// `doValidateMoveCopy`: a folder does not go into itself, and a change of case is not a replace.
fn rename(from: &Path, to: &Path, overwrite: bool) -> Result<(), FileError> {
    fs::symlink_metadata(from)?;
    if same_path(from, to) {
        // Only the case changes, or nothing.
        fs::rename(from, to)?;
        return Ok(());
    }
    check_target(from, to, overwrite)?;
    if let Some(folder) = to.parent() {
        fs::create_dir_all(folder)?;
    }
    let mut copied = false;
    replace(to, || match fs::rename(from, to) {
        Err(err) if err.kind() == ErrorKind::CrossesDevices => {
            copied = true;
            copy_as_it_is(from, to)
        }
        renamed => renamed,
    })?;
    if copied {
        delete(from, false)?;
    }
    Ok(())
}

/// Copies for a move to another file system: a link stays a link where the system lets anybody make
/// one.
fn copy_as_it_is(from: &Path, to: &Path) -> io::Result<()> {
    #[cfg(unix)]
    if fs::symlink_metadata(from)?.is_symlink() {
        return std::os::unix::fs::symlink(fs::read_link(from)?, to);
    }
    let metadata = fs::metadata(from)?;
    if metadata.is_dir() {
        fs::create_dir(to)?;
        for entry in fs::read_dir(from)? {
            let entry = entry?;
            copy_as_it_is(&entry.path(), &to.join(entry.file_name()))?;
        }
        return fs::set_permissions(to, metadata.permissions());
    }
    if !metadata.is_file() {
        let name = from.display();
        return Err(io::Error::other(format!("{name} is not a regular file.")));
    }
    fs::copy(from, to)?;
    Ok(())
}

fn copy(from: &Path, to: &Path, overwrite: bool) -> Result<(), FileError> {
    let metadata = fs::metadata(from)?;
    if same_path(from, to) {
        return Err(FileError::Exists);
    }
    check_target(from, to, overwrite)?;
    if let Some(folder) = to.parent() {
        fs::create_dir_all(folder)?;
    }
    replace(to, || {
        if metadata.is_dir() {
            copy_folder(from, to)
        } else {
            fs::copy(from, to).map(|_| ())
        }
    })
}

/// A path for something that is there for a moment, in the folder of `path`.
pub(crate) fn beside(path: &Path) -> PathBuf {
    static COUNT: AtomicU64 = AtomicU64::new(0);
    let count = COUNT.fetch_add(1, Ordering::Relaxed);
    path.with_file_name(format!(".xscode-{}-{count}", std::process::id()))
}

/// Makes what is to be at `to`. What is there now is deleted once that is done, and comes back when
/// it fails.
fn replace(to: &Path, make: impl FnOnce() -> io::Result<()>) -> Result<(), FileError> {
    let before = if fs::symlink_metadata(to).is_ok() {
        let before = beside(to);
        fs::rename(to, &before)?;
        Some(before)
    } else {
        None
    };
    if let Err(err) = make() {
        // The part that was made.
        let _ = delete(to, false);
        if let Some(before) = before {
            fs::rename(before, to)?;
        }
        return Err(err.into());
    }
    before.map_or(Ok(()), |before| delete(&before, false))
}

fn copy_folder(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if fs::metadata(entry.path())?.is_dir() {
            copy_folder(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

/// Fails when `to` is inside `from`, or is taken and may not be replaced.
fn check_target(from: &Path, to: &Path, overwrite: bool) -> Result<(), FileError> {
    if relative(from, to).is_some() {
        return Err(FileError::IntoItself);
    }
    if !overwrite && fs::symlink_metadata(to).is_ok() {
        return Err(FileError::Exists);
    }
    Ok(())
}

/// The same file or folder, maybe in another case.
fn same_path(a: &Path, b: &Path) -> bool {
    a == b || (cfg!(windows) && relative(a, b).is_some_and(|rest| rest.as_os_str().is_empty()))
}

fn delete(path: &Path, to_trash: bool) -> Result<(), FileError> {
    let metadata = fs::symlink_metadata(path)?;
    if to_trash {
        return trash::delete(path).map_err(|err| FileError::NoTrash(err.to_string()));
    }
    if metadata.is_dir() {
        fs::remove_dir_all(path)?;
    } else {
        fs::remove_file(path)?;
    }
    Ok(())
}

fn write(path: &Path, bytes: &[u8], options: WriteOptions) -> Result<FileStat, FileError> {
    match fs::metadata(path) {
        Ok(metadata) => {
            if metadata.is_dir() {
                return Err(FileError::IsFolder);
            }
            match options.expected {
                Expected::Same(expected)
                    if has_changed(path, bytes, expected, stat(&metadata)?) =>
                {
                    return Err(FileError::Changed);
                }
                Expected::Missing if differs(path, bytes, metadata.len()) => {
                    return Err(FileError::Exists);
                }
                _ => {}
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
    // streams of the file.
    let mut file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)?;
    let written = (|| {
        // Not emptied first: if another program has locked the file, nothing is lost.
        file.write_all(bytes)?;
        file.set_len(bytes.len() as u64)?;
        file.sync_data()?;
        // Windows can set the time of the change when the file closes.
        drop(file);
        stat(&fs::metadata(path)?)
    })();
    written.map_err(|err| FileError::Incomplete(err.to_string()))
}

/// A later time alone is not enough: some file systems change it without a reason. So the size
/// has to differ too, and the content from what is about to be written.
fn has_changed(path: &Path, bytes: &[u8], expected: FileStat, now: FileStat) -> bool {
    if now.modified <= expected.modified || now.size == expected.size {
        return false;
    }
    differs(path, bytes, now.size)
}

fn differs(path: &Path, bytes: &[u8], size: u64) -> bool {
    size != bytes.len() as u64 || fs::read(path).map_or(true, |content| content != bytes)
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
