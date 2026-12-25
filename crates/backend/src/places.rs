//! The files of this machine and of its WSL distros, told apart by their path, as VS Code's
//! `fileService.ts` has a provider for each scheme. What goes from one to the other is read here and
//! written there (`doMoveCopy`). (MIT, Copyright (c) Microsoft Corporation.)

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use crate::local::beside;
use crate::wsl::WslPath;
use crate::{
    Backend, DirEntry, Expected, FileContent, FileError, FileStat, LocalBackend, Reply, Stat,
    Watch, WriteOptions, ignores_case,
};

type Connect = Box<dyn Fn(&str) -> Arc<dyn Backend> + Send + Sync>;

/// The backend of the app.
pub struct Places {
    local: Arc<dyn Backend>,
    distros: Mutex<HashMap<String, Arc<dyn Backend>>>,
    distro: Connect,
}

impl Places {
    /// `distro` gives the backend of a WSL distro. It is called once for each, when a path in it is
    /// used for the first time.
    pub fn new(distro: impl Fn(&str) -> Arc<dyn Backend> + Send + Sync + 'static) -> Self {
        Places {
            local: Arc::new(LocalBackend),
            distros: Mutex::default(),
            distro: Box::new(distro),
        }
    }

    fn at(&self, path: &Path) -> Arc<dyn Backend> {
        let Some(WslPath { distro, .. }) = WslPath::parse(path) else {
            return self.local.clone();
        };
        let mut distros = self.distros.lock().unwrap_or_else(PoisonError::into_inner);
        // `wsl.exe` finds a distro without case as well.
        let known = distros.entry(distro.to_lowercase());
        known.or_insert_with(|| (self.distro)(&distro)).clone()
    }
}

/// A path, and the backend that has it.
type Place = (Arc<dyn Backend>, PathBuf);

/// Copies between two places, or moves. As in VS Code, a link is copied as what it points to, and
/// one that points nowhere is an error. Unlike there, what is replaced goes only when the copy is
/// whole: it is made beside `to` first.
async fn transfer(from: Place, to: Place, overwrite: bool, moves: bool) -> Result<(), FileError> {
    let ((there, from), (here, to)) = (from, to);
    let is_folder = there.stat(&from).await?.is_folder;
    if !overwrite {
        match here.stat(&to).await {
            Ok(_) => return Err(FileError::Exists),
            Err(FileError::NotFound) => {}
            Err(error) => return Err(error),
        }
    }
    let copy = beside(&to);
    let copied = async {
        if is_folder {
            here.create_folder(&copy).await?;
        } else {
            copy_file(&*there, &from, &*here, &copy).await?;
        }
        let is_same = is_itself(&*there, &from, &to, &copy, is_folder).await?;
        if !is_same {
            if is_folder {
                copy_folder(&*there, &from, &*here, &copy).await?;
            }
            here.rename(&copy, &to, overwrite).await?;
        }
        Ok::<bool, FileError>(is_same)
    };
    let is_same = match copied.await {
        Ok(false) => false,
        other => {
            // Gone already when the connection is.
            let _ = here.delete(&copy, false).await;
            other?
        }
    };
    if is_same {
        // At most the case of its name changes.
        return match to.file_name() {
            Some(name) if moves => there.rename(&from, &from.with_file_name(name), false).await,
            _ => Err(FileError::Exists),
        };
    }
    if moves {
        match there.delete(&from, false).await {
            // It was in what was replaced.
            Err(FileError::NotFound) => {}
            deleted => return deleted,
        }
    }
    Ok(())
}

/// Whether `from` and `to` are one file by two paths, as `C:\a` and `/mnt/c/a` in a distro. Where a
/// drive is in a distro is for the user to choose, so this looks from the one side for `copy`, which
/// was made beside `to` on the other. A folder that would go into itself is an error.
async fn is_itself(
    there: &dyn Backend,
    from: &Path,
    to: &Path,
    copy: &Path,
    is_folder: bool,
) -> Result<bool, FileError> {
    let Some(name) = copy.file_name() else {
        return Ok(false);
    };
    let is_there = async |path: PathBuf| match there.stat(&path).await {
        Ok(_) => Ok(true),
        Err(error @ FileError::NoConnection(_)) => Err(error),
        Err(_) => Ok(false),
    };
    let names = [from, to].map(|path| {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        if ignores_case(from) || ignores_case(to) {
            name.to_lowercase()
        } else {
            name.into_owned()
        }
    });
    if names[0] == names[1] && is_there(from.with_file_name(name)).await? {
        return Ok(true);
    }
    if is_folder {
        let mut below = PathBuf::from(name);
        let mut parent = to.parent();
        loop {
            if is_there(from.join(&below)).await? {
                return Err(FileError::IntoItself);
            }
            let Some(folder) = parent.and_then(Path::file_name) else {
                break;
            };
            below = Path::new(folder).join(below);
            parent = parent.and_then(Path::parent);
        }
    }
    Ok(false)
}

/// Copies what is in a folder into one that is new.
async fn copy_folder(
    there: &dyn Backend,
    from: &Path,
    here: &dyn Backend,
    to: &Path,
) -> Result<(), FileError> {
    let mut left = vec![(from.to_owned(), to.to_owned())];
    while let Some((from, to)) = left.pop() {
        for entry in there.list(&from).await? {
            let (from, to) = (from.join(&entry.name), to.join(&entry.name));
            let copied = if entry.is_folder {
                here.create_folder(&to).await
            } else {
                copy_file(there, &from, here, &to).await
            };
            copied.map_err(|error| match error {
                FileError::Exists => FileError::Other(format!(
                    "'{}' and another name there differ only in case, which are one name here.",
                    from.display()
                )),
                FileError::NotFound => FileError::Other(format!(
                    "'{}' does not exist, or is a link to nothing.",
                    from.display()
                )),
                error => error,
            })?;
            if entry.is_folder {
                left.push((from, to));
            }
        }
    }
    Ok(())
}

/// Copies a file to where there is none.
async fn copy_file(
    there: &dyn Backend,
    from: &Path,
    here: &dyn Backend,
    to: &Path,
) -> Result<(), FileError> {
    let content = there.read(from).await?;
    let new = WriteOptions {
        expected: Expected::Missing,
        unlock: false,
    };
    here.write(to, content.bytes, new).await?;
    Ok(())
}

impl Backend for Places {
    fn read(&self, path: &Path) -> Reply<FileContent> {
        self.at(path).read(path)
    }

    fn write(&self, path: &Path, bytes: Vec<u8>, options: WriteOptions) -> Reply<FileStat> {
        self.at(path).write(path, bytes, options)
    }

    fn list(&self, path: &Path) -> Reply<Vec<DirEntry>> {
        self.at(path).list(path)
    }

    fn stat(&self, path: &Path) -> Reply<Stat> {
        self.at(path).stat(path)
    }

    fn create_folder(&self, path: &Path) -> Reply<()> {
        self.at(path).create_folder(path)
    }

    fn rename(&self, from: &Path, to: &Path, overwrite: bool) -> Reply<()> {
        let (there, here) = (self.at(from), self.at(to));
        if Arc::ptr_eq(&there, &here) {
            return here.rename(from, to, overwrite);
        }
        let (from, to) = ((there, from.to_owned()), (here, to.to_owned()));
        Box::pin(transfer(from, to, overwrite, true))
    }

    fn copy(&self, from: &Path, to: &Path, overwrite: bool) -> Reply<()> {
        let (there, here) = (self.at(from), self.at(to));
        if Arc::ptr_eq(&there, &here) {
            return here.copy(from, to, overwrite);
        }
        let (from, to) = ((there, from.to_owned()), (here, to.to_owned()));
        Box::pin(transfer(from, to, overwrite, false))
    }

    fn delete(&self, path: &Path, to_trash: bool) -> Reply<()> {
        self.at(path).delete(path, to_trash)
    }

    fn has_trash(&self, path: &Path) -> bool {
        self.at(path).has_trash(path)
    }

    fn watch(&self, root: &Path, excludes: &[String]) -> Result<Watch, FileError> {
        self.at(root).watch(root, excludes)
    }
}
