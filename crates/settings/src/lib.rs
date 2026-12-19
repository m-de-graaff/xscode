//! The user's `settings.json` and `keybindings.json`, with VS Code 1.150.0's names and defaults.
//! Reads text, not files: the caller finds and reads those.

mod chord;
mod explorer;
mod json;
mod keybindings;
mod resolver;
mod values;
mod when;
mod workbench;

pub use chord::{Chord, parse_chords};
pub use explorer::{
    AutoReveal, ExcludeRule, ExplorerOptions, FileNesting, GlobMap, IncrementalNaming,
    Lexicographic, PathSeparator, SortOrder, UndoConfirm,
};
pub use json::set_setting;
pub use keybindings::{Rule, default_rules, user_rules};
pub use resolver::{Resolution, Resolver};
pub use serde_json::Value;
pub use values::{AutoSave, FileOptions, HotExit, Settings};
pub use when::{Context, When};
pub use workbench::{
    ActivityBarLocation, OpensMaximized, PanelLocation, SideBarLocation, WorkbenchOptions,
};
