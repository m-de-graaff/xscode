//! The state file: one `redb` database in the user data folder.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use redb::{Database, ReadableDatabase, ReadableTable, TableDefinition, TableError};

use crate::editors::EditorsState;
use crate::layout::LayoutState;
use crate::recent::{CommandHistory, EditorHistory, RecentlyOpened};
use crate::window::WindowState;
use crate::workspace::{WorkspaceId, WorkspaceState};

/// The state file's name in the user data folder.
pub const STATE_FILE: &str = "state.redb";

/// The user data folder's name. The app's name is not chosen yet.
const APP_DIR: &str = "xscode";

/// UI state: small values, JSON-encoded so added fields don't break older files.
const UI_STATE: TableDefinition<&str, &[u8]> = TableDefinition::new("ui_state");
const MAIN_WINDOW: &str = "window.main";
const LAYOUT: &str = "workbench.layout";
/// The folder that was open when the app last closed.
const LAST_FOLDER: &str = "workspace.last";
/// The editors of the window without a folder.
const EMPTY_WINDOW: &str = "editors.emptyWindow";
/// File > Open Recent's folders and files, VS Code's `history.recentlyOpenedPathsList`.
const RECENTLY_OPENED: &str = "history.recentlyOpenedPathsList";
/// The editor history of the window without a folder; a workspace's is under its id.
const EMPTY_WINDOW_HISTORY: &str = "history.entries.emptyWindow";
/// VS Code's `commandPalette.mru.cache` and `commandPalette.mru.counter`.
const COMMAND_HISTORY: &str = "commandPalette.mru";
/// Do Not Disturb mode, for every window: VS Code's application key.
const DO_NOT_DISTURB: &str = "notifications.doNotDisturbMode";

#[derive(Debug, thiserror::Error)]
pub enum StateError {
    #[error("could not create {path}: {source}")]
    CreateDir {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error(transparent)]
    Database(#[from] redb::Error),
    #[error("could not encode the state: {0}")]
    Encode(#[from] serde_json::Error),
}

pub struct StateStore {
    db: Database,
}

impl StateStore {
    /// Opens `state.redb` in `dir`, creating both if needed. Fails while the file is open in
    /// another `StateStore`, in this process or another (`redb`'s `DatabaseAlreadyOpen`).
    pub fn open(dir: &Path) -> Result<Self, StateError> {
        std::fs::create_dir_all(dir).map_err(|source| StateError::CreateDir {
            path: dir.to_path_buf(),
            source,
        })?;
        let db = Database::create(dir.join(STATE_FILE)).map_err(redb::Error::from)?;
        Ok(Self { db })
    }

    /// The main window's saved placement. `None` when nothing was saved, or when what was saved
    /// no longer parses (a format this version does not know).
    pub fn load_window(&self) -> Result<Option<WindowState>, StateError> {
        Ok(self
            .get(MAIN_WINDOW)?
            .and_then(|bytes| serde_json::from_slice(&bytes).ok()))
    }

    pub fn save_window(&self, state: &WindowState) -> Result<(), StateError> {
        let bytes = serde_json::to_vec(state)?;
        self.put(MAIN_WINDOW, &bytes).map_err(StateError::from)
    }

    /// The layout as it was when the window closed, or the layout of a new window when nothing
    /// was saved or what was saved no longer parses.
    pub fn load_layout(&self) -> Result<LayoutState, StateError> {
        Ok(self
            .get(LAYOUT)?
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default())
    }

    pub fn save_layout(&self, layout: &LayoutState) -> Result<(), StateError> {
        let bytes = serde_json::to_vec(layout)?;
        self.put(LAYOUT, &bytes).map_err(StateError::from)
    }

    /// What was kept for a workspace, or nothing kept when nothing was saved or it no longer
    /// parses.
    pub fn load_workspace(&self, id: &WorkspaceId) -> Result<WorkspaceState, StateError> {
        Ok(self
            .get(&workspace_key(id))?
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default())
    }

    pub fn save_workspace(
        &self,
        id: &WorkspaceId,
        state: &WorkspaceState,
    ) -> Result<(), StateError> {
        let bytes = serde_json::to_vec(state)?;
        self.put(&workspace_key(id), &bytes)
            .map_err(StateError::from)
    }

    /// The folder that was open when the app last closed, to open again.
    pub fn load_last_folder(&self) -> Result<Option<PathBuf>, StateError> {
        Ok(self
            .get(LAST_FOLDER)?
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .flatten())
    }

    pub fn save_last_folder(&self, folder: Option<&Path>) -> Result<(), StateError> {
        let bytes = serde_json::to_vec(&folder)?;
        self.put(LAST_FOLDER, &bytes).map_err(StateError::from)
    }

    /// The editors of the window without a folder, as they were when it last closed.
    pub fn load_empty_window(&self) -> Result<Option<EditorsState>, StateError> {
        Ok(self
            .get(EMPTY_WINDOW)?
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .flatten())
    }

    pub fn save_empty_window(&self, editors: Option<&EditorsState>) -> Result<(), StateError> {
        let bytes = serde_json::to_vec(&editors)?;
        self.put(EMPTY_WINDOW, &bytes).map_err(StateError::from)
    }

    /// File > Open Recent's folders and files; none when nothing was saved or it no longer
    /// parses.
    pub fn load_recently_opened(&self) -> Result<RecentlyOpened, StateError> {
        self.load_or_default(RECENTLY_OPENED)
    }

    pub fn save_recently_opened(&self, recent: &RecentlyOpened) -> Result<(), StateError> {
        self.save(RECENTLY_OPENED, recent)
    }

    /// The editor history of a workspace, or with `None` of the window without a folder.
    pub fn load_editor_history(
        &self,
        id: Option<&WorkspaceId>,
    ) -> Result<EditorHistory, StateError> {
        self.load_or_default(&history_key(id))
    }

    pub fn save_editor_history(
        &self,
        id: Option<&WorkspaceId>,
        history: &EditorHistory,
    ) -> Result<(), StateError> {
        self.save(&history_key(id), history)
    }

    /// The commands run from the command palette.
    pub fn load_command_history(&self) -> Result<CommandHistory, StateError> {
        self.load_or_default(COMMAND_HISTORY)
    }

    pub fn save_command_history(&self, commands: &CommandHistory) -> Result<(), StateError> {
        self.save(COMMAND_HISTORY, commands)
    }

    /// Whether Do Not Disturb mode is on.
    pub fn load_do_not_disturb(&self) -> Result<bool, StateError> {
        self.load_or_default(DO_NOT_DISTURB)
    }

    pub fn save_do_not_disturb(&self, on: bool) -> Result<(), StateError> {
        self.save(DO_NOT_DISTURB, &on)
    }

    fn load_or_default<T: serde::de::DeserializeOwned + Default>(
        &self,
        key: &str,
    ) -> Result<T, StateError> {
        Ok(self
            .get(key)?
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default())
    }

    fn save<T: serde::Serialize>(&self, key: &str, value: &T) -> Result<(), StateError> {
        let bytes = serde_json::to_vec(value)?;
        self.put(key, &bytes).map_err(StateError::from)
    }

    fn get(&self, key: &str) -> Result<Option<Vec<u8>>, redb::Error> {
        let txn = self.db.begin_read()?;
        let table = match txn.open_table(UI_STATE) {
            Ok(table) => table,
            // Nothing was ever written.
            Err(TableError::TableDoesNotExist(_)) => return Ok(None),
            Err(err) => return Err(err.into()),
        };
        Ok(table.get(key)?.map(|value| value.value().to_vec()))
    }

    fn put(&self, key: &str, value: &[u8]) -> Result<(), redb::Error> {
        let txn = self.db.begin_write()?;
        {
            let mut table = txn.open_table(UI_STATE)?;
            table.insert(key, value)?;
        }
        txn.commit()?;
        Ok(())
    }
}

fn workspace_key(id: &WorkspaceId) -> String {
    format!("workspace.{}", id.as_str())
}

fn history_key(id: Option<&WorkspaceId>) -> String {
    match id {
        Some(id) => format!("history.entries.{}", id.as_str()),
        None => EMPTY_WINDOW_HISTORY.to_owned(),
    }
}

/// Where state is kept unless `--user-data-dir` says otherwise: `%LOCALAPPDATA%\xscode` on
/// Windows (per machine, like window placement), `$XDG_DATA_HOME/xscode` or
/// `~/.local/share/xscode` elsewhere.
pub fn default_user_data_dir() -> Option<PathBuf> {
    user_data_dir_from(|name| std::env::var_os(name))
}

fn user_data_dir_from(var: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let non_empty = |name: &str| {
        var(name)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
    };
    let base = if cfg!(windows) {
        non_empty("LOCALAPPDATA")?
    } else {
        non_empty("XDG_DATA_HOME")
            .or_else(|| non_empty("HOME").map(|home| home.join(".local").join("share")))?
    };
    Some(base.join(APP_DIR))
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;
    use std::path::PathBuf;

    use super::*;
    use crate::window::{Rect, WindowMode};

    fn sample() -> WindowState {
        WindowState {
            mode: WindowMode::Maximized,
            bounds: Rect::new(10.0, 20.0, 800.0, 600.0),
            display: Some("a".into()),
        }
    }

    #[test]
    fn open_creates_the_folder_and_the_file() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("nested").join("user-data");
        StateStore::open(&dir).unwrap();
        assert!(dir.join(STATE_FILE).is_file());
    }

    #[test]
    fn a_new_store_has_no_window_state() {
        let tmp = tempfile::tempdir().unwrap();
        let store = StateStore::open(tmp.path()).unwrap();
        assert_eq!(store.load_window().unwrap(), None);
    }

    #[test]
    fn saved_state_survives_reopening() {
        let tmp = tempfile::tempdir().unwrap();
        StateStore::open(tmp.path())
            .unwrap()
            .save_window(&sample())
            .unwrap();
        let store = StateStore::open(tmp.path()).unwrap();
        assert_eq!(store.load_window().unwrap(), Some(sample()));
    }

    #[test]
    fn do_not_disturb_is_off_until_turned_on_and_survives_reopening() {
        let tmp = tempfile::tempdir().unwrap();
        let store = StateStore::open(tmp.path()).unwrap();
        assert!(!store.load_do_not_disturb().unwrap());
        store.save_do_not_disturb(true).unwrap();
        drop(store);
        let store = StateStore::open(tmp.path()).unwrap();
        assert!(store.load_do_not_disturb().unwrap());
        // VS Code's key, `notifications.doNotDisturbMode`, with its value.
        assert_eq!(store.get(DO_NOT_DISTURB).unwrap().unwrap(), b"true");
    }

    #[test]
    fn an_unreadable_value_reads_as_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        let store = StateStore::open(tmp.path()).unwrap();
        store.put(MAIN_WINDOW, b"not json").unwrap();
        assert_eq!(store.load_window().unwrap(), None);
    }

    #[test]
    fn the_layout_survives_reopening() {
        let tmp = tempfile::tempdir().unwrap();
        let layout = LayoutState {
            side_bar_hidden: true,
            side_bar_width: Some(222.0),
            ..LayoutState::default()
        };
        let store = StateStore::open(tmp.path()).unwrap();
        assert_eq!(store.load_layout().unwrap(), LayoutState::default());
        store.save_layout(&layout).unwrap();
        drop(store);
        let store = StateStore::open(tmp.path()).unwrap();
        assert_eq!(store.load_layout().unwrap(), layout);
        store.put(LAYOUT, b"[]").unwrap();
        assert_eq!(store.load_layout().unwrap(), LayoutState::default());
    }

    #[test]
    fn a_second_open_of_the_same_file_fails() {
        let tmp = tempfile::tempdir().unwrap();
        let _first = StateStore::open(tmp.path()).unwrap();
        assert!(StateStore::open(tmp.path()).is_err());
    }

    #[cfg(windows)]
    #[test]
    fn user_data_is_under_local_app_data() {
        let dir = user_data_dir_from(|name| {
            (name == "LOCALAPPDATA").then(|| OsString::from(r"C:\Users\u\AppData\Local"))
        });
        assert_eq!(dir, Some(PathBuf::from(r"C:\Users\u\AppData\Local\xscode")));
        assert_eq!(user_data_dir_from(|_| None), None);
    }

    #[cfg(not(windows))]
    #[test]
    fn user_data_prefers_xdg_data_home() {
        let dir = user_data_dir_from(|name| match name {
            "XDG_DATA_HOME" => Some(OsString::from("/data")),
            "HOME" => Some(OsString::from("/home/u")),
            _ => None,
        });
        assert_eq!(dir, Some(PathBuf::from("/data/xscode")));
    }

    #[cfg(not(windows))]
    #[test]
    fn user_data_falls_back_to_home() {
        let dir = user_data_dir_from(|name| match name {
            "XDG_DATA_HOME" => Some(OsString::new()),
            "HOME" => Some(OsString::from("/home/u")),
            _ => None,
        });
        assert_eq!(dir, Some(PathBuf::from("/home/u/.local/share/xscode")));
        assert_eq!(user_data_dir_from(|_| None), None);
    }
}
