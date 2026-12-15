//! App state kept between runs: the main window's placement now; recent projects and the local
//! history index later. UI-free, so it builds and is tested on Linux.

pub mod store;
pub mod window;

pub use store::{STATE_FILE, StateError, StateStore, default_user_data_dir};
pub use window::{
    DEFAULT_SIZE, Display, MINIMUM_SIZE, Rect, WindowMode, WindowState, default_state, restore,
    validate,
};
