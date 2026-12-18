//! App state kept between runs: the main window's placement and the backups of unsaved text now;
//! recent projects and the local history index later. UI-free, so it builds and is tested on Linux.

pub mod backup;
pub mod store;
pub mod window;

pub use backup::{BACKUPS_DIR, Backup, Backups, Meta, Resource};
pub use store::{STATE_FILE, StateError, StateStore, default_user_data_dir};
pub use window::{
    DEFAULT_SIZE, Display, MINIMUM_SIZE, Rect, WindowMode, WindowState, default_state, restore,
    validate,
};
