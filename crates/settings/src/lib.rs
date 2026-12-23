//! The user's `settings.json` and `keybindings.json`, with VS Code 1.150.0's names and defaults.
//! Reads text, not files: the caller finds and reads those.

mod chord;
mod editors;
mod explorer;
mod json;
mod keybindings;
mod markdown_preview;
mod resolver;
mod search;
mod values;
mod when;
mod workbench;
mod zen_mode;

pub use chord::{Chord, parse_chords};
pub use editors::{
    DoubleClickTab, EditorPartOptions, LabelFormat, NavigationScope, OpenEditorsSortOrder,
    OpenPositioning, PinnedTabSizing, PreventPinnedClose, ScrollbarSizing, ShowTabs, SideBySide,
    SplitSizing, TabActionLocation, TabSizing, UntitledLabelFormat,
};
pub use explorer::{
    AutoReveal, ExcludeRule, ExplorerOptions, FileNesting, GlobMap, IncrementalNaming,
    Lexicographic, PathSeparator, SortOrder, UndoConfirm,
};
pub use json::set_setting;
pub use keybindings::{Rule, default_rules, user_rules};
pub use markdown_preview::MarkdownPreviewOptions;
pub use resolver::{Resolution, Resolver};
pub use search::{
    ActionsPosition, CollapseResults, HistorySortOrder, QuickOpenOptions, SearchEditorDoubleClick,
    SearchEditorOptions, SearchMode, SearchOptions, SearchSortOrder, SearchViewMode,
};
pub use serde_json::Value;
pub use values::{AutoSave, FileOptions, HotExit, Settings};
pub use when::{Context, When};
pub use workbench::{
    ActivityBarLocation, NotificationsPosition, OpensMaximized, PanelLocation, SideBarLocation,
    WorkbenchOptions,
};
pub use zen_mode::ZenModeOptions;
