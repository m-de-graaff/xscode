//! A folder opened as the workspace: its id, and what is kept for it between runs. The id follows
//! VS Code 1.150.0's `getSingleFolderWorkspaceIdentifier`
//! (`src/vs/platform/workspaces/node/workspaces.ts`, MIT, Copyright (c) Microsoft Corporation):
//! the MD5 of the folder's path and its birth time, so a folder made again is another workspace.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use backend::wsl::WslPath;
use md5::{Digest, Md5};
use serde::{Deserialize, Serialize};

use crate::editors::{EditorsState, Resource};

/// The id of a folder opened as the workspace: 32 hex digits.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct WorkspaceId(String);

impl WorkspaceId {
    /// The id of a folder. `None` when it is on this machine and cannot be read. One in a WSL distro
    /// is not looked at, as that would start the distro and wait for it: its path is the id, as
    /// VS Code does for a remote folder.
    pub fn for_folder(folder: &Path) -> Option<Self> {
        if let Some(WslPath { distro, path }) = WslPath::parse(folder) {
            // However the folder is written: the name of a distro has no case.
            let folder = format!("//wsl.localhost/{}{path}", distro.to_lowercase());
            return Some(Self::for_folder_path(&fs_path(Path::new(&folder)), None));
        }
        let metadata = std::fs::metadata(folder).ok()?;
        if !metadata.is_dir() {
            return None;
        }
        // Linux has no birth time; VS Code takes the inode there.
        #[cfg(unix)]
        let salt = {
            use std::os::unix::fs::MetadataExt;
            Some(metadata.ino())
        };
        #[cfg(not(unix))]
        let salt = metadata
            .created()
            .ok()
            .and_then(|born| born.duration_since(std::time::UNIX_EPOCH).ok())
            .and_then(|since| u64::try_from(since.as_millis()).ok());
        Some(Self::for_folder_path(&fs_path(folder), salt))
    }

    /// `URI.fsPath` of the folder, and its salt: `md5(fsPath + salt)`, an absent salt adding
    /// nothing.
    pub fn for_folder_path(fs_path: &str, salt: Option<u64>) -> Self {
        let salt = salt.map(|salt| salt.to_string()).unwrap_or_default();
        Self(md5_hex(format!("{fs_path}{salt}").as_bytes()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// `URI.fsPath` on Windows: the drive letter in lower case, `\` between the parts.
fn fs_path(path: &Path) -> String {
    let text = path.to_string_lossy();
    if !cfg!(windows) {
        return text.into_owned();
    }
    let text = text.replace('/', "\\");
    let bytes = text.as_bytes();
    if bytes.len() > 1 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        format!("{}{}", text[..1].to_ascii_lowercase(), &text[1..])
    } else {
        text
    }
}

/// The MD5 of some bytes, in lower-case hex.
pub fn md5_hex(bytes: &[u8]) -> String {
    let digest = Md5::digest(bytes);
    digest
        .iter()
        .fold(String::with_capacity(32), |mut hex, byte| {
            let _ = write!(hex, "{byte:02x}");
            hex
        })
}

/// Match case, whole word, regex and preserve case of find, as VS Code keeps them per workspace
/// (`editor.matchCase`, `editor.wholeWord`, `editor.isRegex`, `editor.preserveCase`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FindState {
    pub match_case: bool,
    pub whole_word: bool,
    pub regex: bool,
    pub preserve_case: bool,
}

/// The Search view as VS Code keeps it per workspace: its inputs and toggles (the view state's
/// `query.contentPattern`, `query.replaceText`, `query.folderIncludes`, `query.folderExclusions`,
/// `query.regex`, `query.wholeWords`, `query.caseSensitive`, `query.preserveCase`,
/// `query.onlyOpenEditors`, `query.useExcludesAndIgnoreFiles`, `view.showReplace` and
/// `query.queryDetailsExpanded`), and what was typed in them before (`search.history.mru`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SearchState {
    pub query: String,
    pub replace: String,
    pub includes: String,
    pub excludes: String,
    pub regex: bool,
    pub whole_word: bool,
    pub match_case: bool,
    pub preserve_case: bool,
    pub only_open_editors: bool,
    pub use_excludes: bool,
    pub show_replace: bool,
    pub details_expanded: bool,
    pub history: SearchHistory,
}

impl Default for SearchState {
    /// A new view: Use Exclude Settings and Ignore Files is on.
    fn default() -> Self {
        Self {
            query: String::new(),
            replace: String::new(),
            includes: String::new(),
            excludes: String::new(),
            regex: false,
            whole_word: false,
            match_case: false,
            preserve_case: false,
            only_open_editors: false,
            use_excludes: true,
            show_replace: false,
            details_expanded: false,
            history: SearchHistory::default(),
        }
    }
}

/// What was typed in each of the Search view's inputs, the oldest first.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SearchHistory {
    pub search: Vec<String>,
    pub replace: Vec<String>,
    pub include: Vec<String>,
    pub exclude: Vec<String>,
}

/// What is kept for a workspace: the explorer's open folders, relative to the workspace folder
/// with `/` between their parts, and how far it was scrolled (VS Code's
/// `workbench.explorer.treeViewState`); find's options; the editor groups and their tabs; the
/// Search view. Before
/// tabs, only the file that was open was kept.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WorkspaceState {
    pub expanded: Vec<String>,
    pub scroll_top: f32,
    pub open_file: Option<PathBuf>,
    pub find: FindState,
    pub editors: Option<EditorsState>,
    pub search: SearchState,
}

impl WorkspaceState {
    /// The editors, or one with the file that was open when only that was kept.
    pub fn editors_or_open_file(&self) -> Option<EditorsState> {
        self.editors.clone().or_else(|| {
            let file = self.open_file.clone()?;
            Some(EditorsState::single(Resource::File(file)))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::StateStore;

    #[test]
    fn the_search_view_reads_back_and_starts_with_the_excludes_on() {
        let state = WorkspaceState {
            search: SearchState {
                query: "needle".into(),
                regex: true,
                history: SearchHistory {
                    search: vec!["a".into(), "needle".into()],
                    ..SearchHistory::default()
                },
                ..SearchState::default()
            },
            ..WorkspaceState::default()
        };
        let json = serde_json::to_string(&state).unwrap();
        assert_eq!(
            serde_json::from_str::<WorkspaceState>(&json).unwrap(),
            state
        );
        let old: WorkspaceState = serde_json::from_str(r#"{ "scroll_top": 1.0 }"#).unwrap();
        assert!(old.search.use_excludes);
    }

    #[test]
    fn the_id_is_vscodes_md5_of_the_path_and_the_birth_time() {
        // `createHash('md5').update('d:\\dev\\xscode').update('1734567890123')`.
        let id = WorkspaceId::for_folder_path(r"d:\dev\xscode", Some(1_734_567_890_123));
        assert_eq!(id.as_str(), md5_hex(b"d:\\dev\\xscode1734567890123"));
        assert_eq!(id.as_str().len(), 32);
        let without_time = WorkspaceId::for_folder_path("/home/u/p", None);
        assert_eq!(without_time.as_str(), md5_hex(b"/home/u/p"));
    }

    #[test]
    fn md5_is_md5() {
        assert_eq!(md5_hex(b""), "d41d8cd98f00b204e9800998ecf8427e");
        assert_eq!(
            md5_hex(b"The quick brown fox jumps over the lazy dog"),
            "9e107d9d372bb6826bd81d3542a419d6"
        );
    }

    #[cfg(windows)]
    #[test]
    fn a_folder_on_disk_has_the_drive_letter_in_lower_case() {
        let dir = tempfile::tempdir().unwrap();
        let id = WorkspaceId::for_folder(dir.path()).unwrap();
        let text = dir.path().to_string_lossy().into_owned();
        let lower = format!("{}{}", text[..1].to_lowercase(), &text[1..]);
        let born = std::fs::metadata(dir.path()).unwrap().created().unwrap();
        let millis = born
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis();
        assert_eq!(id.as_str(), md5_hex(format!("{lower}{millis}").as_bytes()));
    }

    #[test]
    #[cfg(windows)]
    fn a_folder_in_a_distro_has_an_id_without_being_read() {
        let id = |folder: &str| WorkspaceId::for_folder(Path::new(folder)).unwrap();
        let folder = r"\\wsl.localhost\no-such-distro\home\me";
        assert_eq!(id(folder).as_str(), md5_hex(folder.as_bytes()));
        assert_eq!(id(r"\\wsl.localhost\no-such-distro\home\me\"), id(folder));
        assert_ne!(id(r"\\wsl.localhost\no-such-distro\home\Me"), id(folder));
        assert_eq!(id(r"\\wsl$\No-Such-Distro\home\me"), id(folder));
    }

    #[test]
    fn a_missing_folder_has_no_id() {
        let dir = tempfile::tempdir().unwrap();
        assert!(WorkspaceId::for_folder(&dir.path().join("missing")).is_none());
    }

    #[test]
    fn workspace_state_is_kept_per_workspace() {
        let tmp = tempfile::tempdir().unwrap();
        let store = StateStore::open(tmp.path()).unwrap();
        let a = WorkspaceId::for_folder_path("/a", None);
        let b = WorkspaceId::for_folder_path("/b", None);
        assert_eq!(store.load_workspace(&a).unwrap(), WorkspaceState::default());
        let state = WorkspaceState {
            expanded: vec!["src".into(), "src/ui".into()],
            scroll_top: 44.0,
            open_file: Some("/a/src/lib.rs".into()),
            find: FindState {
                match_case: true,
                whole_word: false,
                regex: true,
                preserve_case: true,
            },
            editors: None,
            search: SearchState::default(),
        };
        store.save_workspace(&a, &state).unwrap();
        assert_eq!(store.load_workspace(&a).unwrap(), state);
        assert_eq!(store.load_workspace(&b).unwrap(), WorkspaceState::default());
    }

    #[test]
    fn the_last_folder_is_kept() {
        let tmp = tempfile::tempdir().unwrap();
        let store = StateStore::open(tmp.path()).unwrap();
        assert_eq!(store.load_last_folder().unwrap(), None);
        store.save_last_folder(Some("/a/b".as_ref())).unwrap();
        drop(store);
        let store = StateStore::open(tmp.path()).unwrap();
        assert_eq!(
            store.load_last_folder().unwrap(),
            Some(std::path::PathBuf::from("/a/b"))
        );
        store.save_last_folder(None).unwrap();
        assert_eq!(store.load_last_folder().unwrap(), None);
    }

    #[test]
    fn backups_of_a_workspace_are_in_its_own_folder() {
        let tmp = tempfile::tempdir().unwrap();
        let id = WorkspaceId::for_folder_path("/a", None);
        let backups = crate::Backups::for_workspace(tmp.path(), Some(&id));
        let resource = crate::Resource::Untitled("Untitled-1".into());
        let expected = tmp
            .path()
            .join(crate::BACKUPS_DIR)
            .join(id.as_str())
            .join("untitled")
            .join(resource.hash());
        assert_eq!(backups.path(&resource), expected);
        let empty = crate::Backups::for_workspace(tmp.path(), None);
        assert!(
            empty
                .path(&resource)
                .starts_with(tmp.path().join("Backups").join("main"))
        );
    }
}
