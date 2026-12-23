//! App state kept between runs: the main window's placement, its layout, the backups of unsaved
//! text, the last folder and what is kept per folder, the folders and files opened recently, each
//! workspace's editor history and the commands run from the palette; the local history index
//! later. UI-free, so it builds and is tested on Linux.

pub mod backup;
pub mod editors;
pub mod layout;
pub mod recent;
pub mod store;
pub mod window;
pub mod workspace;

pub use backup::{BACKUPS_DIR, Backup, Backups, Meta, Resource};
pub use editors::{
    EditorState, EditorsState, GroupState, Orientation, PaneState, PreviewTabState, SerializedGrid,
    SerializedNode, ViewState,
};
pub use layout::{
    CenteredViewState, LayoutState, PanelPosition, SideBarView, ZenModeExitInfo, ZenModeWasVisible,
};
pub use recent::{
    CommandHistory, EditorHistory, MAX_EDITOR_HISTORY, MAX_RECENT_ENTRIES, RecentlyOpened,
    same_path,
};
pub use store::{STATE_FILE, StateError, StateStore, default_user_data_dir};
pub use window::{
    DEFAULT_SIZE, Display, MINIMUM_SIZE, Rect, WindowMode, WindowState, default_state, restore,
    validate,
};
pub use workspace::{FindState, SearchHistory, SearchState, WorkspaceId, WorkspaceState, md5_hex};
