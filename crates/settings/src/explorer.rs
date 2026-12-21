//! The settings of the explorer and of what it hides, as VS Code 1.150.0 registers them in
//! `src/vs/workbench/contrib/files/browser/files.contribution.ts`.

use std::collections::BTreeMap;

use serde_json::Value;

use crate::editors::OpenEditorsSortOrder;

/// What a glob pattern of `files.exclude` and the like does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExcludeRule {
    /// `true`.
    Always,
    /// `false`: the pattern is there but does nothing, as to show what a default hides.
    Off,
    /// `{ "when": "$(basename).ts" }`: only when a sibling with this name is there.
    When(String),
}

/// Glob patterns and what each does, merged key by key over the defaults as VS Code merges
/// objects.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GlobMap(BTreeMap<String, ExcludeRule>);

impl GlobMap {
    pub(crate) fn of(patterns: &[&str]) -> Self {
        Self(
            patterns
                .iter()
                .map(|pattern| ((*pattern).to_owned(), ExcludeRule::Always))
                .collect(),
        )
    }

    pub fn get(&self, pattern: &str) -> Option<&ExcludeRule> {
        self.0.get(pattern)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&String, &ExcludeRule)> {
        self.0.iter()
    }

    /// These patterns with `other`'s on top, as VS Code adds `search.exclude` to `files.exclude`.
    pub fn merged(&self, other: &GlobMap) -> GlobMap {
        let mut map = self.0.clone();
        map.extend(
            other
                .0
                .iter()
                .map(|(key, rule)| (key.clone(), rule.clone())),
        );
        GlobMap(map)
    }

    /// The patterns that are on.
    pub fn patterns(&self) -> Vec<String> {
        self.0
            .iter()
            .filter(|(_, rule)| **rule != ExcludeRule::Off)
            .map(|(pattern, _)| pattern.clone())
            .collect()
    }

    /// Takes the patterns of an object; a value that is not one of [`ExcludeRule`]'s is left out.
    pub(crate) fn merge(&mut self, value: &Value) {
        let Value::Object(object) = value else { return };
        for (pattern, value) in object {
            let rule = match value {
                Value::Bool(true) => ExcludeRule::Always,
                Value::Bool(false) => ExcludeRule::Off,
                Value::Object(when) => match when.get("when").and_then(Value::as_str) {
                    Some(when) => ExcludeRule::When(when.to_owned()),
                    None => continue,
                },
                _ => continue,
            };
            self.0.insert(pattern.clone(), rule);
        }
    }
}

/// `files.exclude`'s default.
pub(crate) fn default_files_exclude() -> GlobMap {
    GlobMap::of(&[
        "**/.git",
        "**/.svn",
        "**/.hg",
        "**/.jj",
        "**/.DS_Store",
        "**/Thumbs.db",
    ])
}

/// `files.watcherExclude`'s default, without `**` patterns, which are slow to match.
pub(crate) fn default_watcher_exclude() -> GlobMap {
    GlobMap::of(&[
        ".git/objects/**",
        ".git/subtree-cache/**",
        ".hg/store/**",
        "*/.git/objects/**",
        "*/.git/subtree-cache/**",
        "*/.hg/store/**",
    ])
}

/// `explorer.autoReveal`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutoReveal {
    Off,
    /// Opens the file's folders, selects it and scrolls it into view.
    On,
    /// Opens the folders and selects the file, without scrolling.
    FocusNoScroll,
}

/// `explorer.confirmUndo`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UndoConfirm {
    /// Asks before every undo.
    Verbose,
    /// Asks before an undo that deletes, or once the operation is a while ago.
    Default,
    /// Asks only before an undo after the explorer had lost the focus.
    Light,
}

/// `explorer.sortOrder`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortOrder {
    /// Folders first, then files, each by name.
    Default,
    /// Files and folders together, by name.
    Mixed,
    /// Files first, then folders, each by name.
    FilesFirst,
    /// By extension, folders first.
    Type,
    /// The newest first, folders first.
    Modified,
    /// As `Default`, and a folder named as a file comes right after it.
    FoldersNestsFiles,
}

/// `explorer.sortOrderLexicographicOptions`: how names compare.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lexicographic {
    /// Upper and lower case mixed.
    Default,
    /// Upper case before lower case.
    Upper,
    /// Lower case before upper case.
    Lower,
    /// By code point.
    Unicode,
}

/// `explorer.incrementalNaming`: the name of a pasted copy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IncrementalNaming {
    /// `a copy.txt`, `a copy 2.txt`.
    Simple,
    /// A number at the end goes up: `a1.txt`, `a2.txt`.
    Smart,
    /// No copy under the same name: the paste asks to replace.
    Disabled,
}

/// `explorer.copyPathSeparator` and `explorer.copyRelativePathSeparator`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathSeparator {
    Slash,
    Backslash,
    /// The system's.
    Auto,
}

/// `explorer.fileNesting.*`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileNesting {
    pub enabled: bool,
    /// Nested files are shown at first.
    pub expand: bool,
    /// A parent pattern with at most one `*`, and its children's patterns, comma separated.
    pub patterns: Vec<(String, String)>,
}

impl Default for FileNesting {
    fn default() -> Self {
        let patterns = [
            ("*.ts", "${capture}.js"),
            (
                "*.js",
                "${capture}.js.map, ${capture}.min.js, ${capture}.d.ts",
            ),
            ("*.jsx", "${capture}.js"),
            ("*.tsx", "${capture}.ts"),
            ("tsconfig.json", "tsconfig.*.json"),
            (
                "package.json",
                "package-lock.json, yarn.lock, pnpm-lock.yaml, bun.lockb, bun.lock",
            ),
        ];
        Self {
            enabled: false,
            expand: true,
            patterns: patterns
                .iter()
                .map(|(parent, children)| ((*parent).to_owned(), (*children).to_owned()))
                .collect(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExplorerOptions {
    pub auto_reveal: AutoReveal,
    /// `explorer.autoRevealExclude`: files that are not revealed.
    pub auto_reveal_exclude: GlobMap,
    pub enable_drag_and_drop: bool,
    pub confirm_drag_and_drop: bool,
    pub confirm_delete: bool,
    pub enable_undo: bool,
    pub confirm_undo: UndoConfirm,
    pub sort_order: SortOrder,
    pub lexicographic: Lexicographic,
    pub sort_order_reverse: bool,
    pub incremental_naming: IncrementalNaming,
    pub compact_folders: bool,
    pub copy_relative_path_separator: PathSeparator,
    pub copy_path_separator: PathSeparator,
    /// Hides what the `.gitignore` files ignore.
    pub exclude_git_ignore: bool,
    pub file_nesting: FileNesting,
    /// `explorer.openEditors.visible`: the most rows the Open Editors view shows before it
    /// scrolls. At least 1.
    pub open_editors_visible: usize,
    /// `explorer.openEditors.minVisible`: the rows it has at least.
    pub open_editors_min_visible: usize,
    pub open_editors_sort_order: OpenEditorsSortOrder,
}

impl Default for ExplorerOptions {
    fn default() -> Self {
        Self {
            auto_reveal: AutoReveal::On,
            auto_reveal_exclude: GlobMap::of(&["**/node_modules", "**/bower_components"]),
            enable_drag_and_drop: true,
            confirm_drag_and_drop: true,
            confirm_delete: true,
            enable_undo: true,
            confirm_undo: UndoConfirm::Default,
            sort_order: SortOrder::Default,
            lexicographic: Lexicographic::Default,
            sort_order_reverse: false,
            incremental_naming: IncrementalNaming::Simple,
            compact_folders: true,
            copy_relative_path_separator: PathSeparator::Auto,
            copy_path_separator: PathSeparator::Auto,
            exclude_git_ignore: false,
            file_nesting: FileNesting::default(),
            open_editors_visible: 9,
            open_editors_min_visible: 0,
            open_editors_sort_order: OpenEditorsSortOrder::EditorOrder,
        }
    }
}

impl ExplorerOptions {
    /// Takes one setting. Returns false when it is not one of these.
    pub(crate) fn set(&mut self, name: &str, value: &Value) -> bool {
        let text = value.as_str();
        let flag = value.as_bool();
        match name {
            "explorer.autoReveal" => match (flag, text) {
                (Some(true), _) => self.auto_reveal = AutoReveal::On,
                (Some(false), _) => self.auto_reveal = AutoReveal::Off,
                (_, Some("focusNoScroll")) => self.auto_reveal = AutoReveal::FocusNoScroll,
                _ => {}
            },
            "explorer.autoRevealExclude" => self.auto_reveal_exclude.merge(value),
            "explorer.openEditors.visible" => {
                let rows = value.as_u64().filter(|rows| *rows >= 1);
                set(
                    &mut self.open_editors_visible,
                    rows.map(|rows| rows as usize),
                );
            }
            "explorer.openEditors.minVisible" => {
                let rows = value.as_u64().map(|rows| rows as usize);
                set(&mut self.open_editors_min_visible, rows);
            }
            "explorer.openEditors.sortOrder" => set(
                &mut self.open_editors_sort_order,
                text.and_then(OpenEditorsSortOrder::parse),
            ),
            "explorer.enableDragAndDrop" => set(&mut self.enable_drag_and_drop, flag),
            "explorer.confirmDragAndDrop" => set(&mut self.confirm_drag_and_drop, flag),
            "explorer.confirmDelete" => set(&mut self.confirm_delete, flag),
            "explorer.enableUndo" => set(&mut self.enable_undo, flag),
            "explorer.confirmUndo" => set(
                &mut self.confirm_undo,
                match text {
                    Some("verbose") => Some(UndoConfirm::Verbose),
                    Some("default") => Some(UndoConfirm::Default),
                    Some("light") => Some(UndoConfirm::Light),
                    _ => None,
                },
            ),
            "explorer.sortOrder" => set(
                &mut self.sort_order,
                match text {
                    Some("default") => Some(SortOrder::Default),
                    Some("mixed") => Some(SortOrder::Mixed),
                    Some("filesFirst") => Some(SortOrder::FilesFirst),
                    Some("type") => Some(SortOrder::Type),
                    Some("modified") => Some(SortOrder::Modified),
                    Some("foldersNestsFiles") => Some(SortOrder::FoldersNestsFiles),
                    _ => None,
                },
            ),
            "explorer.sortOrderLexicographicOptions" => set(
                &mut self.lexicographic,
                match text {
                    Some("default") => Some(Lexicographic::Default),
                    Some("upper") => Some(Lexicographic::Upper),
                    Some("lower") => Some(Lexicographic::Lower),
                    Some("unicode") => Some(Lexicographic::Unicode),
                    _ => None,
                },
            ),
            "explorer.sortOrderReverse" => set(&mut self.sort_order_reverse, flag),
            "explorer.incrementalNaming" => set(
                &mut self.incremental_naming,
                match text {
                    Some("simple") => Some(IncrementalNaming::Simple),
                    Some("smart") => Some(IncrementalNaming::Smart),
                    Some("disabled") => Some(IncrementalNaming::Disabled),
                    _ => None,
                },
            ),
            "explorer.compactFolders" => set(&mut self.compact_folders, flag),
            "explorer.copyRelativePathSeparator" => {
                set(&mut self.copy_relative_path_separator, separator(text));
            }
            "explorer.copyPathSeparator" => set(&mut self.copy_path_separator, separator(text)),
            "explorer.excludeGitIgnore" => set(&mut self.exclude_git_ignore, flag),
            "explorer.fileNesting.enabled" => set(&mut self.file_nesting.enabled, flag),
            "explorer.fileNesting.expand" => set(&mut self.file_nesting.expand, flag),
            "explorer.fileNesting.patterns" => {
                let Value::Object(object) = value else {
                    return true;
                };
                let patterns = &mut self.file_nesting.patterns;
                for (parent, children) in object {
                    let Some(children) = children.as_str() else {
                        continue;
                    };
                    match patterns.iter_mut().find(|(known, _)| known == parent) {
                        Some(pattern) => pattern.1 = children.to_owned(),
                        None => patterns.push((parent.clone(), children.to_owned())),
                    }
                }
            }
            _ => return false,
        }
        true
    }
}

fn set<T>(field: &mut T, value: Option<T>) {
    if let Some(value) = value {
        *field = value;
    }
}

fn separator(text: Option<&str>) -> Option<PathSeparator> {
    match text {
        Some("/") => Some(PathSeparator::Slash),
        Some("\\") => Some(PathSeparator::Backslash),
        Some("auto") => Some(PathSeparator::Auto),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Settings;

    #[test]
    fn the_defaults_are_vscodes() {
        let explorer = ExplorerOptions::default();
        assert_eq!(explorer.auto_reveal, AutoReveal::On);
        assert!(explorer.enable_drag_and_drop && explorer.confirm_drag_and_drop);
        assert!(explorer.confirm_delete && explorer.enable_undo);
        assert_eq!(explorer.confirm_undo, UndoConfirm::Default);
        assert_eq!(explorer.sort_order, SortOrder::Default);
        assert_eq!(explorer.lexicographic, Lexicographic::Default);
        assert!(!explorer.sort_order_reverse);
        assert_eq!(explorer.incremental_naming, IncrementalNaming::Simple);
        assert!(explorer.compact_folders);
        assert_eq!(explorer.copy_path_separator, PathSeparator::Auto);
        assert!(!explorer.exclude_git_ignore);
        assert!(!explorer.file_nesting.enabled && explorer.file_nesting.expand);
        assert_eq!(
            explorer.file_nesting.patterns[0],
            ("*.ts".to_owned(), "${capture}.js".to_owned())
        );
        assert_eq!(explorer.file_nesting.patterns.len(), 6);
        let exclude = &Settings::default().files_exclude;
        let keys: Vec<_> = exclude.iter().map(|(key, _)| key.as_str()).collect();
        assert_eq!(
            keys,
            [
                "**/.DS_Store",
                "**/.git",
                "**/.hg",
                "**/.jj",
                "**/.svn",
                "**/Thumbs.db"
            ]
        );
        let watcher = &Settings::default().watcher_exclude;
        assert!(watcher.get(".git/objects/**") == Some(&ExcludeRule::Always));
    }

    #[test]
    fn every_explorer_setting_is_read() {
        let text = r#"{
            "explorer.autoReveal": "focusNoScroll",
            "explorer.autoRevealExclude": { "**/dist": true },
            "explorer.enableDragAndDrop": false,
            "explorer.confirmDragAndDrop": false,
            "explorer.confirmDelete": false,
            "explorer.enableUndo": false,
            "explorer.confirmUndo": "verbose",
            "explorer.sortOrder": "foldersNestsFiles",
            "explorer.sortOrderLexicographicOptions": "upper",
            "explorer.sortOrderReverse": true,
            "explorer.incrementalNaming": "smart",
            "explorer.compactFolders": false,
            "explorer.copyRelativePathSeparator": "/",
            "explorer.copyPathSeparator": "\\",
            "explorer.excludeGitIgnore": true,
            "explorer.fileNesting.enabled": true,
            "explorer.fileNesting.expand": false,
            "explorer.fileNesting.patterns": { "*.rs": "${capture}.md" },
            "files.autoSaveWorkspaceFilesOnly": true
        }"#;
        let settings = Settings::parse(text).unwrap();
        let explorer = &settings.explorer;
        assert_eq!(explorer.auto_reveal, AutoReveal::FocusNoScroll);
        assert_eq!(
            explorer.auto_reveal_exclude.get("**/dist"),
            Some(&ExcludeRule::Always)
        );
        assert!(!explorer.enable_drag_and_drop && !explorer.confirm_drag_and_drop);
        assert!(!explorer.confirm_delete && !explorer.enable_undo);
        assert_eq!(explorer.confirm_undo, UndoConfirm::Verbose);
        assert_eq!(explorer.sort_order, SortOrder::FoldersNestsFiles);
        assert_eq!(explorer.lexicographic, Lexicographic::Upper);
        assert!(explorer.sort_order_reverse);
        assert_eq!(explorer.incremental_naming, IncrementalNaming::Smart);
        assert!(!explorer.compact_folders);
        assert_eq!(explorer.copy_relative_path_separator, PathSeparator::Slash);
        assert_eq!(explorer.copy_path_separator, PathSeparator::Backslash);
        assert!(explorer.exclude_git_ignore);
        assert!(explorer.file_nesting.enabled && !explorer.file_nesting.expand);
        // A map replaces the default one's keys only where it has them, as VS Code merges
        // objects.
        assert!(
            explorer
                .file_nesting
                .patterns
                .contains(&("*.rs".to_owned(), "${capture}.md".to_owned()))
        );
        assert!(settings.files.auto_save_workspace_files_only);
    }

    #[test]
    fn exclude_patterns_merge_with_the_defaults() {
        let text = r#"{
            "files.exclude": {
                "**/.git": false,
                "**/node_modules": true,
                "**/*.js": { "when": "$(basename).ts" },
                "!**/node_modules/@types": true,
                "bad": 3
            },
            "files.watcherExclude": { "**/target/**": true }
        }"#;
        let settings = Settings::parse(text).unwrap();
        let exclude = &settings.files_exclude;
        assert_eq!(exclude.get("**/.git"), Some(&ExcludeRule::Off));
        assert_eq!(exclude.get("**/.svn"), Some(&ExcludeRule::Always));
        assert_eq!(exclude.get("**/node_modules"), Some(&ExcludeRule::Always));
        assert_eq!(
            exclude.get("**/*.js"),
            Some(&ExcludeRule::When("$(basename).ts".into()))
        );
        assert_eq!(
            exclude.get("!**/node_modules/@types"),
            Some(&ExcludeRule::Always)
        );
        assert_eq!(exclude.get("bad"), None);
        assert_eq!(
            settings.watcher_exclude.patterns(),
            [
                "**/target/**",
                "*/.git/objects/**",
                "*/.git/subtree-cache/**",
                "*/.hg/store/**",
                ".git/objects/**",
                ".git/subtree-cache/**",
                ".hg/store/**",
            ]
        );
    }

    #[test]
    fn folder_settings_go_over_the_users() {
        let user =
            r#"{ "editor.tabSize": 2, "files.hotExit": "off", "files.exclude": { "a": true } }"#;
        let folder = r#"{ "editor.tabSize": 8, "files.hotExit": "onExitAndWindowClose", "files.exclude": { "b": true } }"#;
        let settings = Settings::parse_layers(user, folder).unwrap();
        assert_eq!(settings.editor.tab_size, 8);
        // An application setting is the user's only, as in VS Code.
        assert_eq!(settings.files.hot_exit, crate::HotExit::Off);
        assert_eq!(settings.files_exclude.get("a"), Some(&ExcludeRule::Always));
        assert_eq!(settings.files_exclude.get("b"), Some(&ExcludeRule::Always));
        assert!(Settings::parse_layers(user, "[").is_err());
    }
}
