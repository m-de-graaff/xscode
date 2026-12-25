//! The files of this machine and of its WSL distros, told apart by their path, as VS Code's
//! `fileService.ts` has a provider for each scheme. What goes from one to the other is read here and
//! written there (`doMoveCopy`). (MIT, Copyright (c) Microsoft Corporation.)

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use crate::wsl::WslPath;
use crate::{
    Backend, DirEntry, FileContent, FileError, FileStat, LocalBackend, Reply, Stat, Watch,
    WriteOptions,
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

/// Copies between two places. As in VS Code, a link is copied as what it points to.
async fn copy_across(
    from: (Arc<dyn Backend>, PathBuf),
    to: (Arc<dyn Backend>, PathBuf),
    overwrite: bool,
) -> Result<(), FileError> {
    let ((there, from), (here, to)) = (from, to);
    let is_folder = there.stat(&from).await?.is_folder;
    match here.stat(&to).await {
        Ok(_) if !overwrite => return Err(FileError::Exists),
        Ok(_) => here.delete(&to, false).await?,
        Err(FileError::NotFound) => {}
        Err(error) => return Err(error),
    }
    let mut left = vec![(from, to, is_folder)];
    while let Some((from, to, is_folder)) = left.pop() {
        if is_folder {
            here.create_folder(&to).await?;
            for entry in there.list(&from).await? {
                let (from, to) = (from.join(&entry.name), to.join(&entry.name));
                left.push((from, to, entry.is_folder));
            }
        } else {
            let content = there.read(&from).await?;
            here.write(&to, content.bytes, WriteOptions::default())
                .await?;
        }
    }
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
        let (from, to) = (from.to_owned(), to.to_owned());
        Box::pin(async move {
            copy_across((there.clone(), from.clone()), (here, to), overwrite).await?;
            there.delete(&from, false).await
        })
    }

    fn copy(&self, from: &Path, to: &Path, overwrite: bool) -> Reply<()> {
        let (there, here) = (self.at(from), self.at(to));
        if Arc::ptr_eq(&there, &here) {
            return here.copy(from, to, overwrite);
        }
        let (from, to) = (from.to_owned(), to.to_owned());
        Box::pin(copy_across((there, from), (here, to), overwrite))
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
