//! The settings of finding files and of quick open: VS Code 1.150.0's `search.*`, as
//! `src/vs/workbench/contrib/search/browser/search.common.contribution.ts` and
//! `search.contribution.ts` register them, and `workbench.quickOpen.*` and
//! `workbench.commandPalette.*` of `src/vs/workbench/browser/workbench.contribution.ts`.

use serde_json::Value;

use crate::explorer::GlobMap;

/// `search.quickOpen.history.filterSortOrder`: how the files opened before are sorted while
/// quick open filters them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HistorySortOrder {
    /// By how well they match.
    #[default]
    Default,
    /// The one opened last first.
    Recency,
}

/// `search.sortOrder`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SearchSortOrder {
    /// By folder and file names.
    #[default]
    Default,
    /// By file names, whatever their folders.
    FileNames,
    /// By extension.
    Type,
    /// The file changed last first.
    Modified,
    /// The file with the most matches first.
    CountDescending,
    /// The file with the fewest matches first.
    CountAscending,
}

/// `search.defaultViewMode`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SearchViewMode {
    Tree,
    #[default]
    List,
}

/// `search.collapseResults`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CollapseResults {
    /// Files with fewer than 10 matches are expanded.
    Auto,
    AlwaysCollapse,
    #[default]
    AlwaysExpand,
}

/// `search.actionsPosition`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ActionsPosition {
    Auto,
    #[default]
    Right,
}

/// `search.mode`: where Find in Files searches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SearchMode {
    #[default]
    View,
    ReuseEditor,
    NewEditor,
}

/// `search.searchEditor.doubleClickBehaviour`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SearchEditorDoubleClick {
    SelectWord,
    #[default]
    GoToLocation,
    OpenLocationToSide,
}

/// `search.searchEditor.*`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SearchEditorOptions {
    /// `defaultNumberOfContextLines`; `None` (null) for the prior search editor's.
    pub context_lines: Option<usize>,
    /// `doubleClickBehaviour`.
    pub double_click: SearchEditorDoubleClick,
    /// `reusePriorSearchConfiguration`.
    pub reuse_prior_configuration: bool,
    /// `focusResultsOnSearch`.
    pub focus_results_on_search: bool,
}

impl Default for SearchEditorOptions {
    fn default() -> Self {
        Self {
            context_lines: Some(1),
            double_click: SearchEditorDoubleClick::GoToLocation,
            reuse_prior_configuration: false,
            focus_results_on_search: false,
        }
    }
}

/// `search.*`: what a search leaves out, how the Search view shows it, and what quick open shows
/// of the history.
#[derive(Debug, Clone, PartialEq)]
pub struct SearchOptions {
    /// `search.exclude`, on top of `files.exclude`.
    pub exclude: GlobMap,
    /// `search.useIgnoreFiles`: `.gitignore` and `.ignore` files.
    pub use_ignore_files: bool,
    /// `search.useGlobalIgnoreFiles`: git's `core.excludesFile`.
    pub use_global_ignore_files: bool,
    /// `search.useParentIgnoreFiles`: those in the folders above the workspace folder.
    pub use_parent_ignore_files: bool,
    pub follow_symlinks: bool,
    /// `search.quickOpen.includeHistory`.
    pub quick_open_include_history: bool,
    /// `search.quickOpen.history.filterSortOrder`.
    pub quick_open_history_sort: HistorySortOrder,
    /// `search.maxResults`; `None` (null) for no limit.
    pub max_results: Option<usize>,
    /// `search.smartCase`: a query without capitals ignores case.
    pub smart_case: bool,
    /// `search.searchOnType`.
    pub search_on_type: bool,
    /// `search.searchOnTypeDebouncePeriod`, in milliseconds.
    pub search_on_type_debounce: u64,
    pub sort_order: SearchSortOrder,
    pub default_view_mode: SearchViewMode,
    pub collapse_results: CollapseResults,
    pub show_line_numbers: bool,
    pub actions_position: ActionsPosition,
    pub seed_with_nearest_word: bool,
    pub seed_on_focus: bool,
    pub mode: SearchMode,
    /// `search.quickAccess.preserveInput`: `%` shows the text it had.
    pub quick_access_preserve_input: bool,
    /// `search.ripgrep.maxThreads`; `None` (0) for one a core.
    pub max_threads: Option<usize>,
    pub search_editor: SearchEditorOptions,
}

impl Default for SearchOptions {
    fn default() -> Self {
        Self {
            exclude: GlobMap::of(&["**/node_modules", "**/bower_components", "**/*.code-search"]),
            use_ignore_files: true,
            use_global_ignore_files: false,
            use_parent_ignore_files: false,
            follow_symlinks: true,
            quick_open_include_history: true,
            quick_open_history_sort: HistorySortOrder::Default,
            max_results: Some(20_000),
            smart_case: false,
            search_on_type: true,
            search_on_type_debounce: 300,
            sort_order: SearchSortOrder::Default,
            default_view_mode: SearchViewMode::List,
            collapse_results: CollapseResults::AlwaysExpand,
            show_line_numbers: false,
            actions_position: ActionsPosition::Right,
            seed_with_nearest_word: false,
            seed_on_focus: false,
            mode: SearchMode::View,
            quick_access_preserve_input: false,
            max_threads: None,
            search_editor: SearchEditorOptions::default(),
        }
    }
}

impl SearchOptions {
    /// Takes a `search.*` setting. Returns false for another setting.
    pub(crate) fn set(&mut self, name: &str, value: &Value) -> bool {
        let Some(key) = name.strip_prefix("search.") else {
            return false;
        };
        let flag = |setting: &mut bool| {
            if let Some(flag) = value.as_bool() {
                *setting = flag;
            }
        };
        match key {
            "exclude" => self.exclude.merge(value),
            "useIgnoreFiles" => flag(&mut self.use_ignore_files),
            "useGlobalIgnoreFiles" => flag(&mut self.use_global_ignore_files),
            "useParentIgnoreFiles" => flag(&mut self.use_parent_ignore_files),
            "followSymlinks" => flag(&mut self.follow_symlinks),
            "quickOpen.includeHistory" => flag(&mut self.quick_open_include_history),
            "quickOpen.history.filterSortOrder" => match value.as_str() {
                Some("default") => self.quick_open_history_sort = HistorySortOrder::Default,
                Some("recency") => self.quick_open_history_sort = HistorySortOrder::Recency,
                _ => {}
            },
            "maxResults" => {
                if value.is_null() {
                    self.max_results = None;
                } else if let Some(count) = value.as_f64().filter(|count| *count >= 0.0) {
                    self.max_results = Some(count as usize);
                }
            }
            "smartCase" => flag(&mut self.smart_case),
            "searchOnType" => flag(&mut self.search_on_type),
            "searchOnTypeDebouncePeriod" => {
                if let Some(period) = value.as_f64().filter(|period| *period >= 0.0) {
                    self.search_on_type_debounce = period as u64;
                }
            }
            "sortOrder" => {
                if let Some(order) = value.as_str().and_then(|order| match order {
                    "default" => Some(SearchSortOrder::Default),
                    "fileNames" => Some(SearchSortOrder::FileNames),
                    "type" => Some(SearchSortOrder::Type),
                    "modified" => Some(SearchSortOrder::Modified),
                    "countDescending" => Some(SearchSortOrder::CountDescending),
                    "countAscending" => Some(SearchSortOrder::CountAscending),
                    _ => None,
                }) {
                    self.sort_order = order;
                }
            }
            "defaultViewMode" => match value.as_str() {
                Some("tree") => self.default_view_mode = SearchViewMode::Tree,
                Some("list") => self.default_view_mode = SearchViewMode::List,
                _ => {}
            },
            "collapseResults" => match value.as_str() {
                Some("auto") => self.collapse_results = CollapseResults::Auto,
                Some("alwaysCollapse") => self.collapse_results = CollapseResults::AlwaysCollapse,
                Some("alwaysExpand") => self.collapse_results = CollapseResults::AlwaysExpand,
                _ => {}
            },
            "showLineNumbers" => flag(&mut self.show_line_numbers),
            "actionsPosition" => match value.as_str() {
                Some("auto") => self.actions_position = ActionsPosition::Auto,
                Some("right") => self.actions_position = ActionsPosition::Right,
                _ => {}
            },
            "seedWithNearestWord" => flag(&mut self.seed_with_nearest_word),
            "seedOnFocus" => flag(&mut self.seed_on_focus),
            "mode" => match value.as_str() {
                Some("view") => self.mode = SearchMode::View,
                Some("reuseEditor") => self.mode = SearchMode::ReuseEditor,
                Some("newEditor") => self.mode = SearchMode::NewEditor,
                _ => {}
            },
            "quickAccess.preserveInput" => flag(&mut self.quick_access_preserve_input),
            "ripgrep.maxThreads" => {
                if let Some(count) = value.as_f64().filter(|count| *count >= 0.0) {
                    self.max_threads = (count >= 1.0).then_some(count as usize);
                }
            }
            "searchEditor.defaultNumberOfContextLines" => {
                if value.is_null() {
                    self.search_editor.context_lines = None;
                } else if let Some(count) = value.as_f64().filter(|count| *count >= 0.0) {
                    self.search_editor.context_lines = Some(count as usize);
                }
            }
            "searchEditor.doubleClickBehaviour" => match value.as_str() {
                Some("selectWord") => {
                    self.search_editor.double_click = SearchEditorDoubleClick::SelectWord
                }
                Some("goToLocation") => {
                    self.search_editor.double_click = SearchEditorDoubleClick::GoToLocation
                }
                Some("openLocationToSide") => {
                    self.search_editor.double_click = SearchEditorDoubleClick::OpenLocationToSide
                }
                _ => {}
            },
            "searchEditor.reusePriorSearchConfiguration" => {
                flag(&mut self.search_editor.reuse_prior_configuration)
            }
            "searchEditor.focusResultsOnSearch" => {
                flag(&mut self.search_editor.focus_results_on_search)
            }
            _ => return false,
        }
        true
    }
}

/// `workbench.quickOpen.*` and `workbench.commandPalette.*`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuickOpenOptions {
    /// `workbench.quickOpen.closeOnFocusLost`.
    pub close_on_focus_lost: bool,
    /// `workbench.quickOpen.preserveInput`: Ctrl+P shows the text it had.
    pub preserve_input: bool,
    /// `workbench.commandPalette.history`: how many commands run are listed first; 0 for none.
    pub command_palette_history: usize,
    /// `workbench.commandPalette.preserveInput`.
    pub command_palette_preserve_input: bool,
}

impl Default for QuickOpenOptions {
    fn default() -> Self {
        Self {
            close_on_focus_lost: true,
            preserve_input: false,
            command_palette_history: 50,
            command_palette_preserve_input: false,
        }
    }
}

impl QuickOpenOptions {
    /// Takes a setting of quick open or the command palette. Returns false for another setting.
    pub(crate) fn set(&mut self, name: &str, value: &Value) -> bool {
        let flag = |setting: &mut bool| {
            if let Some(flag) = value.as_bool() {
                *setting = flag;
            }
        };
        match name {
            "workbench.quickOpen.closeOnFocusLost" => flag(&mut self.close_on_focus_lost),
            "workbench.quickOpen.preserveInput" => flag(&mut self.preserve_input),
            "workbench.commandPalette.history" => {
                if let Some(count) = value.as_f64().filter(|count| *count >= 0.0) {
                    self.command_palette_history = count as usize;
                }
            }
            "workbench.commandPalette.preserveInput" => {
                flag(&mut self.command_palette_preserve_input)
            }
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ExcludeRule, Settings};

    #[test]
    fn the_defaults_are_vscodes() {
        let search = SearchOptions::default();
        assert_eq!(
            search.exclude.patterns(),
            ["**/*.code-search", "**/bower_components", "**/node_modules"]
        );
        assert!(search.use_ignore_files && search.follow_symlinks);
        assert!(!search.use_global_ignore_files && !search.use_parent_ignore_files);
        assert!(search.quick_open_include_history);
        assert_eq!(search.quick_open_history_sort, HistorySortOrder::Default);
        let quick_open = QuickOpenOptions::default();
        assert!(quick_open.close_on_focus_lost && !quick_open.preserve_input);
        assert_eq!(quick_open.command_palette_history, 50);
        assert!(!quick_open.command_palette_preserve_input);
    }

    #[test]
    fn every_search_and_quick_open_setting_is_read() {
        let settings = Settings::parse(
            r#"{
                "search.exclude": { "**/node_modules": false, "**/dist": true,
                    "**/*.js": { "when": "$(basename).ts" } },
                "search.useIgnoreFiles": false,
                "search.useGlobalIgnoreFiles": true,
                "search.useParentIgnoreFiles": true,
                "search.followSymlinks": false,
                "search.quickOpen.includeHistory": false,
                "search.quickOpen.history.filterSortOrder": "recency",
                "workbench.quickOpen.closeOnFocusLost": false,
                "workbench.quickOpen.preserveInput": true,
                "workbench.commandPalette.history": 10,
                "workbench.commandPalette.preserveInput": true,
            }"#,
        )
        .unwrap();
        let search = &settings.search;
        assert_eq!(
            search.exclude.get("**/node_modules"),
            Some(&ExcludeRule::Off)
        );
        assert_eq!(search.exclude.get("**/dist"), Some(&ExcludeRule::Always));
        assert_eq!(
            search.exclude.get("**/*.js"),
            Some(&ExcludeRule::When("$(basename).ts".into()))
        );
        assert!(!search.use_ignore_files && !search.follow_symlinks);
        assert!(search.use_global_ignore_files && search.use_parent_ignore_files);
        assert!(!search.quick_open_include_history);
        assert_eq!(search.quick_open_history_sort, HistorySortOrder::Recency);
        let quick_open = settings.quick_open;
        assert!(!quick_open.close_on_focus_lost && quick_open.preserve_input);
        assert_eq!(quick_open.command_palette_history, 10);
        assert!(quick_open.command_palette_preserve_input);
    }

    #[test]
    fn the_search_views_defaults_are_vscodes() {
        let search = SearchOptions::default();
        assert_eq!(search.max_results, Some(20_000));
        assert!(!search.smart_case);
        assert!(search.search_on_type);
        assert_eq!(search.search_on_type_debounce, 300);
        assert_eq!(search.sort_order, SearchSortOrder::Default);
        assert_eq!(search.default_view_mode, SearchViewMode::List);
        assert_eq!(search.collapse_results, CollapseResults::AlwaysExpand);
        assert!(!search.show_line_numbers);
        assert_eq!(search.actions_position, ActionsPosition::Right);
        assert!(!search.seed_with_nearest_word && !search.seed_on_focus);
        assert_eq!(search.mode, SearchMode::View);
        assert!(!search.quick_access_preserve_input);
        assert_eq!(search.max_threads, None);
        let editor = search.search_editor;
        assert_eq!(editor.context_lines, Some(1));
        assert_eq!(editor.double_click, SearchEditorDoubleClick::GoToLocation);
        assert!(!editor.reuse_prior_configuration && !editor.focus_results_on_search);
    }

    #[test]
    fn every_search_view_setting_is_read() {
        let settings = Settings::parse(
            r#"{
                "search.maxResults": null,
                "search.smartCase": true,
                "search.searchOnType": false,
                "search.searchOnTypeDebouncePeriod": 50,
                "search.sortOrder": "countDescending",
                "search.defaultViewMode": "tree",
                "search.collapseResults": "auto",
                "search.showLineNumbers": true,
                "search.actionsPosition": "auto",
                "search.seedWithNearestWord": true,
                "search.seedOnFocus": true,
                "search.mode": "newEditor",
                "search.quickAccess.preserveInput": true,
                "search.ripgrep.maxThreads": 4,
                "search.searchEditor.defaultNumberOfContextLines": 3,
                "search.searchEditor.doubleClickBehaviour": "openLocationToSide",
                "search.searchEditor.reusePriorSearchConfiguration": true,
                "search.searchEditor.focusResultsOnSearch": true,
            }"#,
        )
        .unwrap();
        let search = &settings.search;
        assert_eq!(search.max_results, None);
        assert!(search.smart_case && !search.search_on_type);
        assert_eq!(search.search_on_type_debounce, 50);
        assert_eq!(search.sort_order, SearchSortOrder::CountDescending);
        assert_eq!(search.default_view_mode, SearchViewMode::Tree);
        assert_eq!(search.collapse_results, CollapseResults::Auto);
        assert!(search.show_line_numbers);
        assert_eq!(search.actions_position, ActionsPosition::Auto);
        assert!(search.seed_with_nearest_word && search.seed_on_focus);
        assert_eq!(search.mode, SearchMode::NewEditor);
        assert!(search.quick_access_preserve_input);
        assert_eq!(search.max_threads, Some(4));
        let editor = search.search_editor;
        assert_eq!(editor.context_lines, Some(3));
        assert_eq!(
            editor.double_click,
            SearchEditorDoubleClick::OpenLocationToSide
        );
        assert!(editor.reuse_prior_configuration && editor.focus_results_on_search);

        // The other sort orders and modes, and values that are not valid.
        let read = |text: &str| Settings::parse(text).unwrap().search;
        assert_eq!(
            read(r#"{ "search.sortOrder": "fileNames" }"#).sort_order,
            SearchSortOrder::FileNames
        );
        assert_eq!(
            read(r#"{ "search.sortOrder": "type" }"#).sort_order,
            SearchSortOrder::Type
        );
        assert_eq!(
            read(r#"{ "search.sortOrder": "modified" }"#).sort_order,
            SearchSortOrder::Modified
        );
        assert_eq!(
            read(r#"{ "search.sortOrder": "countAscending" }"#).sort_order,
            SearchSortOrder::CountAscending
        );
        assert_eq!(
            read(r#"{ "search.sortOrder": "sideways" }"#).sort_order,
            SearchSortOrder::Default
        );
        assert_eq!(
            read(r#"{ "search.mode": "reuseEditor" }"#).mode,
            SearchMode::ReuseEditor
        );
        assert_eq!(
            read(r#"{ "search.collapseResults": "alwaysCollapse" }"#).collapse_results,
            CollapseResults::AlwaysCollapse
        );
        assert_eq!(read(r#"{ "search.maxResults": 5 }"#).max_results, Some(5));
        assert_eq!(
            read(r#"{ "search.ripgrep.maxThreads": 0 }"#).max_threads,
            None
        );
        assert_eq!(
            read(r#"{ "search.searchEditor.defaultNumberOfContextLines": null }"#)
                .search_editor
                .context_lines,
            None
        );
        assert_eq!(
            read(r#"{ "search.searchEditor.doubleClickBehaviour": "selectWord" }"#)
                .search_editor
                .double_click,
            SearchEditorDoubleClick::SelectWord
        );
    }

    #[test]
    fn search_exclude_goes_on_top_of_files_exclude() {
        let settings = Settings::parse(
            r#"{
                "files.exclude": { "**/dist": true },
                "search.exclude": { "**/dist": false, "**/out": true }
            }"#,
        )
        .unwrap();
        let merged = settings.files_exclude.merged(&settings.search.exclude);
        assert_eq!(merged.get("**/dist"), Some(&ExcludeRule::Off));
        assert_eq!(merged.get("**/out"), Some(&ExcludeRule::Always));
        assert_eq!(merged.get("**/.git"), Some(&ExcludeRule::Always));
        assert_eq!(merged.get("**/node_modules"), Some(&ExcludeRule::Always));
    }

    #[test]
    fn wrong_values_keep_the_defaults() {
        let settings = Settings::parse(
            r#"{
                "search.useIgnoreFiles": "no",
                "search.quickOpen.history.filterSortOrder": "alphabetical",
                "workbench.commandPalette.history": -1,
            }"#,
        )
        .unwrap();
        assert!(settings.search.use_ignore_files);
        assert_eq!(
            settings.search.quick_open_history_sort,
            HistorySortOrder::Default
        );
        assert_eq!(settings.quick_open.command_palette_history, 50);
    }
}
