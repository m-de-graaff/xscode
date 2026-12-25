//! The folders that are watched, where the system watches a folder with everything in it.

use std::path::{Path, PathBuf};

use globset::GlobSet;
use notify::{RecommendedWatcher, RecursiveMode, Watcher};

use super::watch_error;
use crate::{FileChange, FileError};

/// What is not watched whatever the settings say.
pub const NEVER: [&str; 0] = [];

pub struct Folders {
    root: PathBuf,
    excludes: GlobSet,
}

impl Folders {
    /// Also gives what keeps the watching going.
    pub fn new(
        root: &Path,
        excludes: GlobSet,
        mut watcher: RecommendedWatcher,
    ) -> Result<(Self, RecommendedWatcher), FileError> {
        watcher
            .watch(root, RecursiveMode::Recursive)
            .map_err(watch_error)?;
        let root = root.to_owned();
        Ok((Folders { root, excludes }, watcher))
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn excludes(&self) -> &GlobSet {
        &self.excludes
    }

    pub fn problem(&mut self) -> Option<FileError> {
        None
    }

    pub fn follow(&mut self, _: &mut Vec<FileChange>) {}
}
