//! Backups of text that is not saved, for hot exit. Follows the file format of VS Code 1.150.0's
//! `src/vs/workbench/services/workingCopy/common/workingCopyBackupService.ts`: one file per text,
//! `<folder>/<scheme>/<hash>`, whose first line names the text and its meta, and the text after
//! it in UTF-8.

use std::collections::HashMap;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use serde::{Deserialize, Serialize};

use crate::workspace::WorkspaceId;

/// The backups folder's name in the user data folder.
pub const BACKUPS_DIR: &str = "Backups";

/// The folder of the backups of the main window without a folder, in [`BACKUPS_DIR`]. VS Code
/// names an empty window's folder after the time it opened; this app has one window.
const MAIN_WINDOW: &str = "main";

/// `PREAMBLE_MAX_LENGTH`: a first line this long or longer goes without its meta.
const PREAMBLE_MAX_LENGTH: usize = 10_000;

/// What a backup is of.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Resource {
    /// A file, by its absolute path.
    File(PathBuf),
    /// Text that is in no file, by its name, such as `Untitled-1`.
    Untitled(String),
}

impl Resource {
    fn scheme(&self) -> &'static str {
        match self {
            Resource::File(_) => "file",
            Resource::Untitled(_) => "untitled",
        }
    }

    /// `URI.fsPath`, which VS Code hashes for files and untitled text.
    fn fs_path(&self) -> String {
        match self {
            Resource::File(path) => {
                let path = path.to_string_lossy();
                if cfg!(windows) {
                    lower_drive(&path.replace('/', "\\"))
                } else {
                    path.into_owned()
                }
            }
            Resource::Untitled(name) => name.clone(),
        }
    }

    /// `URI.toString()`, the first part of a backup's first line.
    pub fn to_uri(&self) -> String {
        match self {
            Resource::File(path) => {
                let path = path.to_string_lossy().replace('\\', "/");
                let path = lower_drive(&path);
                let path = if path.starts_with('/') {
                    path
                } else {
                    format!("/{path}")
                };
                format!("file://{}", encode(&path))
            }
            Resource::Untitled(name) => format!("untitled:{}", encode(name)),
        }
    }

    /// The other way round. `None` for what this app does not back up.
    pub fn from_uri(uri: &str) -> Option<Self> {
        if let Some(path) = uri.strip_prefix("file://") {
            let path = decode(path)?;
            // `/c:/a` is `c:\a` on Windows.
            let windows = path.len() > 2 && path.as_bytes()[2] == b':';
            let path = if cfg!(windows) && windows {
                path[1..].replace('/', "\\")
            } else if cfg!(windows) && path.starts_with("//") {
                // `\\server\share\a`, as a path in a WSL distro.
                path.replace('/', "\\")
            } else {
                path
            };
            Some(Resource::File(PathBuf::from(path)))
        } else {
            uri.strip_prefix("untitled:")
                .and_then(decode)
                .map(Resource::Untitled)
        }
    }

    /// `hashIdentifier` without a type id: the backup's file name.
    pub fn hash(&self) -> String {
        hash(&self.fs_path())
    }
}

/// A drive letter is lower case in a VS Code URI.
fn lower_drive(path: &str) -> String {
    let bytes = path.as_bytes();
    let at = usize::from(bytes.first() == Some(&b'/'));
    if bytes.len() > at + 1 && bytes[at].is_ascii_alphabetic() && bytes[at + 1] == b':' {
        let mut path = path.to_owned();
        path[at..=at].make_ascii_lowercase();
        path
    } else {
        path.to_owned()
    }
}

/// Percent-encodes all but the characters that VS Code's `encodeURIComponentFast` keeps in a path.
fn encode(text: &str) -> String {
    let mut encoded = String::with_capacity(text.len());
    for byte in text.bytes() {
        match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' | b'/' => {
                encoded.push(char::from(byte));
            }
            _ => encoded.push_str(&format!("%{byte:02X}")),
        }
    }
    encoded
}

fn decode(text: &str) -> Option<String> {
    let mut bytes = Vec::with_capacity(text.len());
    let mut rest = text.as_bytes();
    while let Some((&byte, after)) = rest.split_first() {
        if byte == b'%' {
            let hex = after.get(..2)?;
            bytes.push(u8::from_str_radix(std::str::from_utf8(hex).ok()?, 16).ok()?);
            rest = &after[2..];
        } else {
            bytes.push(byte);
            rest = after;
        }
    }
    String::from_utf8(bytes).ok()
}

/// `hash(text).toString(16)` from VS Code's `src/vs/base/common/hash.ts`: a 32-bit hash of the
/// UTF-16 units, negative ones with a `-`.
pub fn hash(text: &str) -> String {
    let step = |hash: i32, value: i32| hash.wrapping_mul(31).wrapping_add(value);
    let mut hash = step(0, 149_417);
    for unit in text.encode_utf16() {
        hash = step(hash, i32::from(unit));
    }
    if hash < 0 {
        format!("-{:x}", hash.unsigned_abs())
    } else {
        format!("{hash:x}")
    }
}

/// What a backup of a file knows about the file when the backup was made.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Meta {
    /// When the file was changed last, in milliseconds since 1970, as VS Code's `mtime`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mtime: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<u64>,
    /// The file's encoding, by its `files.encoding` name. VS Code finds it again from the file.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub encoding: Option<String>,
    /// Some bytes of the file were not valid text in its encoding: saving loses them.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub lossy: bool,
    /// Always empty: text files have no type id.
    #[serde(rename = "typeId", default)]
    pub type_id: String,
}

/// A backup as it was read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Backup {
    pub resource: Resource,
    pub meta: Meta,
    pub text: String,
}

/// The backups of the main window. Clones share the order of the writes.
#[derive(Debug, Clone)]
pub struct Backups {
    folder: PathBuf,
    order: Arc<Mutex<Order>>,
}

/// Writes and deletes of backups happen one at a time, and in the order of their tickets.
#[derive(Debug, Default)]
struct Order {
    next: u64,
    /// The ticket of the last write or delete of each backup.
    done: HashMap<PathBuf, u64>,
}

impl Backups {
    /// The backups of the window without a folder in a user data folder. Nothing is created
    /// until a backup is written.
    pub fn new(user_data_dir: &Path) -> Self {
        Self::for_workspace(user_data_dir, None)
    }

    /// The backups of a workspace, in a folder named by its id as in VS Code; without one, the
    /// window's.
    pub fn for_workspace(user_data_dir: &Path, workspace: Option<&WorkspaceId>) -> Self {
        let name = workspace.map_or(MAIN_WINDOW, WorkspaceId::as_str);
        Self {
            folder: user_data_dir.join(BACKUPS_DIR).join(name),
            order: Arc::default(),
        }
    }

    /// A place in the order of writes and deletes. Take it when the text is taken: a write or
    /// delete with a later ticket wins over one with an earlier one, whichever finishes first.
    pub fn ticket(&self) -> u64 {
        let mut order = self.order.lock().unwrap_or_else(PoisonError::into_inner);
        order.next += 1;
        order.next
    }

    /// Runs `work` on the backup of `resource` unless something with a later ticket was done to
    /// it already. Returns whether it ran.
    fn in_turn(
        &self,
        ticket: u64,
        resource: &Resource,
        work: impl FnOnce(&Path) -> io::Result<()>,
    ) -> io::Result<bool> {
        let mut order = self.order.lock().unwrap_or_else(PoisonError::into_inner);
        let path = self.path(resource);
        if order.done.get(&path).is_some_and(|done| *done > ticket) {
            return Ok(false);
        }
        work(&path)?;
        order.done.insert(path, ticket);
        Ok(true)
    }

    /// `toBackupResource`: where the backup of `resource` is.
    pub fn path(&self, resource: &Resource) -> PathBuf {
        self.folder.join(resource.scheme()).join(resource.hash())
    }

    /// Writes the backup of a text, in place of the one before. The text is written to another
    /// file first, so a backup is whole or not there.
    pub fn write<'a>(
        &self,
        resource: &Resource,
        meta: &Meta,
        text: impl IntoIterator<Item = &'a str>,
    ) -> io::Result<()> {
        self.write_in_turn(self.ticket(), resource, meta, text)
            .map(|_| ())
    }

    /// [`Backups::write`], unless something with a later ticket was done to the backup already.
    /// Returns whether it wrote.
    pub fn write_in_turn<'a>(
        &self,
        ticket: u64,
        resource: &Resource,
        meta: &Meta,
        text: impl IntoIterator<Item = &'a str>,
    ) -> io::Result<bool> {
        self.in_turn(ticket, resource, |path| {
            self.write_file(resource, path, meta, text)
        })
    }

    fn write_file<'a>(
        &self,
        resource: &Resource,
        path: &Path,
        meta: &Meta,
        text: impl IntoIterator<Item = &'a str>,
    ) -> io::Result<()> {
        let folder = path.parent().unwrap_or(&self.folder);
        fs::create_dir_all(folder)?;
        let mut preamble = resource.to_uri();
        let meta = serde_json::to_string(meta).map_err(io::Error::other)?;
        if preamble.len() + 1 + meta.len() < PREAMBLE_MAX_LENGTH {
            preamble.push(' ');
            preamble.push_str(&meta);
        }
        preamble.push('\n');
        let temp = path.with_extension("tmp");
        {
            let mut file = io::BufWriter::new(fs::File::create(&temp)?);
            file.write_all(preamble.as_bytes())?;
            for chunk in text {
                file.write_all(chunk.as_bytes())?;
            }
            file.into_inner()
                .map_err(|err| err.into_error())?
                .sync_all()?;
        }
        fs::rename(&temp, path)
    }

    /// Reads a backup. `None` when there is none, or when it is not a backup: empty, or without
    /// a first line that names a text.
    pub fn read(&self, path: &Path) -> Option<Backup> {
        let bytes = fs::read(path).ok()?;
        let text = String::from_utf8_lossy(&bytes);
        let (preamble, text) = text.split_once('\n')?;
        let (uri, meta) = match preamble.split_once(' ') {
            Some((uri, meta)) if !uri.is_empty() => (uri, Some(meta)),
            _ => (preamble, None),
        };
        let resource = Resource::from_uri(uri)?;
        // Meta that does not parse is no meta, as in VS Code.
        let meta = meta
            .and_then(|meta| serde_json::from_str(meta).ok())
            .unwrap_or_default();
        Some(Backup {
            resource,
            meta,
            text: text.to_owned(),
        })
    }

    /// Reads the backup of `resource`, if there is one.
    pub fn read_of(&self, resource: &Resource) -> Option<Backup> {
        self.read(&self.path(resource))
            .filter(|backup| backup.resource.fs_path() == resource.fs_path())
    }

    /// The backups there are, newest first.
    pub fn list(&self) -> Vec<Backup> {
        let mut found = Vec::new();
        for scheme in ["file", "untitled"] {
            let Ok(entries) = fs::read_dir(self.folder.join(scheme)) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().is_some_and(|ext| ext == "tmp") {
                    continue;
                }
                let modified = entry.metadata().and_then(|meta| meta.modified()).ok();
                if let Some(backup) = self.read(&path) {
                    found.push((modified, backup));
                }
            }
        }
        found.sort_by_key(|(modified, _)| std::cmp::Reverse(*modified));
        found.into_iter().map(|(_, backup)| backup).collect()
    }

    /// `discardBackup`. Missing backups are no error.
    pub fn discard(&self, resource: &Resource) -> io::Result<()> {
        self.discard_in_turn(self.ticket(), resource).map(|_| ())
    }

    /// [`Backups::discard`], unless something with a later ticket was done to the backup
    /// already. Returns whether it ran.
    pub fn discard_in_turn(&self, ticket: u64, resource: &Resource) -> io::Result<bool> {
        self.in_turn(ticket, resource, |path| match fs::remove_file(path) {
            Err(err) if err.kind() != io::ErrorKind::NotFound => Err(err),
            _ => Ok(()),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The hashes from VS Code's `workingCopyBackupService.test.ts`. "If these hashes change
    /// people will lose their backed up files."
    #[test]
    fn hashes_are_vs_codes() {
        assert_eq!(Resource::Untitled("Untitled-1".into()).hash(), "-7f9c1a2e");
        assert_eq!(hash("\\foo"), "20ffaa13");
        assert_eq!(hash("/foo"), "20eb3560");
        assert_eq!(hash("vscode-custom:somePath"), "-44972d98");
    }

    #[cfg(windows)]
    #[test]
    fn files_are_hashed_and_named_as_in_vs_code() {
        let resource = Resource::File(PathBuf::from(r"C:\Foo \n Bar"));
        assert_eq!(resource.fs_path(), r"c:\Foo \n Bar");
        let resource = Resource::File(PathBuf::from("C:\\Foo \n Bar"));
        assert_eq!(resource.to_uri(), "file:///c%3A/Foo%20%0A%20Bar");
        assert_eq!(
            Resource::from_uri(&resource.to_uri()),
            Some(Resource::File(PathBuf::from("c:\\Foo \n Bar")))
        );
    }

    #[test]
    fn untitled_text_round_trips() {
        let resource = Resource::Untitled("Untitled-1".into());
        assert_eq!(resource.to_uri(), "untitled:Untitled-1");
        assert_eq!(Resource::from_uri("untitled:Untitled-1"), Some(resource));
    }

    #[test]
    #[cfg(windows)]
    fn a_file_in_a_distro_comes_back_as_it_was_written() {
        let path = r"\\wsl.localhost\Ubuntu\home\me\a b.rs";
        let uri = Resource::File(path.into()).to_uri();
        let Some(Resource::File(back)) = Resource::from_uri(&uri) else {
            panic!("{uri}");
        };
        assert_eq!(back.to_str(), Some(path));
    }
}
