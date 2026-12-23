//! The command palette: `>` in quick access (Ctrl+Shift+P, F1). Follows VS Code 1.150.0's
//! `src/vs/platform/quickinput/browser/commandsQuickAccess.ts` and
//! `src/vs/workbench/contrib/quickaccess/browser/commandsQuickAccess.ts` (MIT, Copyright (c)
//! Microsoft Corporation): each command with its category and title, as "View: Close Editor",
//! and its keys; the commands used before first under "recently used", the last first, then the
//! others by name under "other commands". Editor commands show when an editor is open, as
//! `getSupportedActions` of the active editor gives them. The titles are VS Code's, from the
//! `title` and `category` of each action and the `CommandPalette` menu.

use std::cmp::Ordering;

use fuzzy::{Scorer, prepare_query};
use gpui::{Context, Window};
use settings::Value;

use crate::commands::{self, Command};
use crate::editors::panes::PaneContent;
use crate::files;
use crate::files::Document;
use crate::icons;
use crate::image_previews::is_svg_file;
use crate::keymap::{self, RunCommand};
use crate::previews::is_markdown;
use crate::quick_access::Purpose;
use crate::quick_pick::{QuickButton, QuickItem};
use crate::shell::Shell;

/// `CommandsQuickAccessProvider.PREFIX`.
pub const COMMANDS_PREFIX: &str = ">";

/// When a command shows in the palette: its `when` and `precondition`, as the state of the
/// workbench answers them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shown {
    Always,
    /// An editor action: an editor is open.
    Editor,
    /// `editorFoldingEnabled`.
    Folding,
    /// `workbenchState != 'empty'`.
    Workspace,
    /// `config.workbench.editor.enablePreview`.
    PreviewEditors,
    /// `!activeEditorIsLastInGroup`.
    NotLastInGroup,
    /// `!activeEditorGroupEmpty`.
    GroupNotEmpty,
    CanGoBack,
    CanGoForward,
    /// `multipleEditorGroups || editorPartMaximizedEditorGroup`.
    SeveralGroups,
    /// `panelVisible`.
    PanelVisible,
    /// The active editor shows the text of a Markdown file.
    MarkdownText,
    /// The active editor is a Markdown preview.
    MarkdownPreview,
    /// The active editor shows a Markdown file as its preview, in the file's own tab.
    MarkdownInPlace,
    /// The active tab is a Markdown file's, as text or as its preview.
    MarkdownFile,
    /// The text of a Markdown file, or a preview.
    MarkdownAny,
    /// The active editor is an image.
    Image,
    /// The active editor shows a drawing as an image.
    SvgImage,
    /// The active editor shows the text of a drawing.
    SvgText,
    /// `inSearchEditor`: the active editor is a Search editor.
    SearchEditor,
    /// `notificationCenterVisible`.
    NotificationCenterVisible,
    /// `notificationToastsVisible`.
    NotificationToastsVisible,
}

/// A command of the palette.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PaletteCommand {
    pub id: &'static str,
    pub category: Option<&'static str>,
    pub title: &'static str,
    pub shown: Shown,
}

impl PaletteCommand {
    /// "Category: Title".
    pub fn label(&self) -> String {
        match self.category {
            Some(category) => format!("{category}: {}", self.title),
            None => self.title.to_owned(),
        }
    }
}

/// The commands of the palette, with VS Code's titles.
pub const PALETTE: &[PaletteCommand] = &[
    PaletteCommand {
        id: "editor.action.selectAll",
        category: None,
        title: "Select All",
        shown: Shown::Editor,
    },
    PaletteCommand {
        id: "expandLineSelection",
        category: None,
        title: "Expand Line Selection",
        shown: Shown::Editor,
    },
    PaletteCommand {
        id: "editor.action.indentLines",
        category: None,
        title: "Indent Line",
        shown: Shown::Editor,
    },
    PaletteCommand {
        id: "editor.action.outdentLines",
        category: None,
        title: "Outdent Line",
        shown: Shown::Editor,
    },
    PaletteCommand {
        id: "editor.action.insertCursorAbove",
        category: None,
        title: "Add Cursor Above",
        shown: Shown::Editor,
    },
    PaletteCommand {
        id: "editor.action.insertCursorBelow",
        category: None,
        title: "Add Cursor Below",
        shown: Shown::Editor,
    },
    PaletteCommand {
        id: "editor.action.insertCursorAtEndOfEachLineSelected",
        category: None,
        title: "Add Cursors to Line Ends",
        shown: Shown::Editor,
    },
    PaletteCommand {
        id: "editor.action.addSelectionToNextFindMatch",
        category: None,
        title: "Add Selection to Next Find Match",
        shown: Shown::Editor,
    },
    PaletteCommand {
        id: "editor.action.moveSelectionToNextFindMatch",
        category: None,
        title: "Move Last Selection to Next Find Match",
        shown: Shown::Editor,
    },
    PaletteCommand {
        id: "editor.action.toggleWordWrap",
        category: None,
        title: "View: Toggle Word Wrap",
        shown: Shown::Editor,
    },
    PaletteCommand {
        id: "editor.action.jumpToBracket",
        category: None,
        title: "Go to Bracket",
        shown: Shown::Editor,
    },
    PaletteCommand {
        id: "editor.action.removeBrackets",
        category: None,
        title: "Remove Brackets",
        shown: Shown::Editor,
    },
    PaletteCommand {
        id: "editor.unfoldRecursively",
        category: None,
        title: "Unfold Recursively",
        shown: Shown::Folding,
    },
    PaletteCommand {
        id: "editor.foldRecursively",
        category: None,
        title: "Fold Recursively",
        shown: Shown::Folding,
    },
    PaletteCommand {
        id: "editor.toggleFoldRecursively",
        category: None,
        title: "Toggle Fold Recursively",
        shown: Shown::Folding,
    },
    PaletteCommand {
        id: "editor.foldAll",
        category: None,
        title: "Fold All",
        shown: Shown::Folding,
    },
    PaletteCommand {
        id: "editor.unfoldAll",
        category: None,
        title: "Unfold All",
        shown: Shown::Folding,
    },
    PaletteCommand {
        id: "editor.foldAllBlockComments",
        category: None,
        title: "Fold All Block Comments",
        shown: Shown::Folding,
    },
    PaletteCommand {
        id: "editor.foldAllMarkerRegions",
        category: None,
        title: "Fold All Regions",
        shown: Shown::Folding,
    },
    PaletteCommand {
        id: "editor.unfoldAllMarkerRegions",
        category: None,
        title: "Unfold All Regions",
        shown: Shown::Folding,
    },
    PaletteCommand {
        id: "editor.foldAllExcept",
        category: None,
        title: "Fold All Except Selected",
        shown: Shown::Folding,
    },
    PaletteCommand {
        id: "editor.unfoldAllExcept",
        category: None,
        title: "Unfold All Except Selected",
        shown: Shown::Folding,
    },
    PaletteCommand {
        id: "editor.toggleFold",
        category: None,
        title: "Toggle Fold",
        shown: Shown::Folding,
    },
    PaletteCommand {
        id: "editor.gotoParentFold",
        category: None,
        title: "Go to Parent Fold",
        shown: Shown::Folding,
    },
    PaletteCommand {
        id: "editor.gotoPreviousFold",
        category: None,
        title: "Go to Previous Folding Range",
        shown: Shown::Folding,
    },
    PaletteCommand {
        id: "editor.gotoNextFold",
        category: None,
        title: "Go to Next Folding Range",
        shown: Shown::Folding,
    },
    PaletteCommand {
        id: "editor.createFoldingRangeFromSelection",
        category: None,
        title: "Create Folding Range from Selection",
        shown: Shown::Folding,
    },
    PaletteCommand {
        id: "editor.removeManualFoldingRanges",
        category: None,
        title: "Remove Manual Folding Ranges",
        shown: Shown::Folding,
    },
    PaletteCommand {
        id: "editor.toggleImportFold",
        category: None,
        title: "Toggle Import Fold",
        shown: Shown::Folding,
    },
    PaletteCommand {
        id: "editor.foldLevel1",
        category: None,
        title: "Fold Level 1",
        shown: Shown::Folding,
    },
    PaletteCommand {
        id: "editor.foldLevel2",
        category: None,
        title: "Fold Level 2",
        shown: Shown::Folding,
    },
    PaletteCommand {
        id: "editor.foldLevel3",
        category: None,
        title: "Fold Level 3",
        shown: Shown::Folding,
    },
    PaletteCommand {
        id: "editor.foldLevel4",
        category: None,
        title: "Fold Level 4",
        shown: Shown::Folding,
    },
    PaletteCommand {
        id: "editor.foldLevel5",
        category: None,
        title: "Fold Level 5",
        shown: Shown::Folding,
    },
    PaletteCommand {
        id: "editor.foldLevel6",
        category: None,
        title: "Fold Level 6",
        shown: Shown::Folding,
    },
    PaletteCommand {
        id: "editor.foldLevel7",
        category: None,
        title: "Fold Level 7",
        shown: Shown::Folding,
    },
    PaletteCommand {
        id: "editor.action.toggleStickyScroll",
        category: Some("View"),
        title: "Toggle Editor Sticky Scroll",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.files.newUntitledFile",
        category: Some("File"),
        title: "New Untitled Text File",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.files.openFile",
        category: Some("File"),
        title: "Open File...",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.files.openFolder",
        category: Some("File"),
        title: "Open Folder...",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.closeFolder",
        category: Some("Workspaces"),
        title: "Close Workspace",
        shown: Shown::Workspace,
    },
    PaletteCommand {
        id: "copyRelativeFilePath",
        category: Some("File"),
        title: "Copy Relative Path of Active File",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.files.save",
        category: Some("File"),
        title: "Save",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.files.saveAs",
        category: Some("File"),
        title: "Save As...",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.closeActiveEditor",
        category: Some("View"),
        title: "Close Editor",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.closeAllEditors",
        category: Some("View"),
        title: "Close All Editors",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.closeEditorsInGroup",
        category: Some("View"),
        title: "Close All Editors in Group",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.closeUnmodifiedEditors",
        category: Some("View"),
        title: "Close Saved Editors in Group",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.keepEditor",
        category: Some("View"),
        title: "Keep Editor",
        shown: Shown::PreviewEditors,
    },
    PaletteCommand {
        id: "workbench.action.pinEditor",
        category: Some("View"),
        title: "Pin Editor",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.unpinEditor",
        category: Some("View"),
        title: "Unpin Editor",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.closeOtherEditors",
        category: Some("View"),
        title: "Close Other Editors in Group",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.closeEditorsToTheRight",
        category: Some("View"),
        title: "Close Editors to the Right in Group",
        shown: Shown::NotLastInGroup,
    },
    PaletteCommand {
        id: "workbench.action.quickOpenPreviousRecentlyUsedEditorInGroup",
        category: Some("View"),
        title: "Quick Open Previous Recently Used Editor in Group",
        shown: Shown::GroupNotEmpty,
    },
    PaletteCommand {
        id: "workbench.action.quickOpenLeastRecentlyUsedEditorInGroup",
        category: Some("View"),
        title: "Quick Open Least Recently Used Editor in Group",
        shown: Shown::GroupNotEmpty,
    },
    PaletteCommand {
        id: "workbench.action.showAllEditors",
        category: Some("File"),
        title: "Show All Editors By Appearance",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.nextEditor",
        category: Some("View"),
        title: "Open Next Editor",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.previousEditor",
        category: Some("View"),
        title: "Open Previous Editor",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.nextEditorInGroup",
        category: Some("View"),
        title: "Open Next Editor in Group",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.previousEditorInGroup",
        category: Some("View"),
        title: "Open Previous Editor in Group",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.lastEditorInGroup",
        category: Some("View"),
        title: "Open Last Editor in Group",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.moveEditorLeftInGroup",
        category: Some("View"),
        title: "Move Editor Left",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.moveEditorRightInGroup",
        category: Some("View"),
        title: "Move Editor Right",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.navigateBack",
        category: None,
        title: "Go Back",
        shown: Shown::CanGoBack,
    },
    PaletteCommand {
        id: "workbench.action.navigateForward",
        category: None,
        title: "Go Forward",
        shown: Shown::CanGoForward,
    },
    PaletteCommand {
        id: "workbench.action.reopenClosedEditor",
        category: Some("View"),
        title: "Reopen Closed Editor",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.closeAllGroups",
        category: Some("View"),
        title: "Close All Editor Groups",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.splitEditor",
        category: Some("View"),
        title: "Split Editor",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.splitEditorOrthogonal",
        category: Some("View"),
        title: "Split Editor Orthogonal",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.splitEditorLeft",
        category: Some("View"),
        title: "Split Editor Left",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.splitEditorRight",
        category: Some("View"),
        title: "Split Editor Right",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.splitEditorUp",
        category: Some("View"),
        title: "Split Editor Up",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.splitEditorDown",
        category: Some("View"),
        title: "Split Editor Down",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.focusFirstEditorGroup",
        category: Some("View"),
        title: "Focus First Editor Group",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.focusLeftGroup",
        category: Some("View"),
        title: "Focus Left Editor Group",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.focusRightGroup",
        category: Some("View"),
        title: "Focus Right Editor Group",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.focusAboveGroup",
        category: Some("View"),
        title: "Focus Editor Group Above",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.focusBelowGroup",
        category: Some("View"),
        title: "Focus Editor Group Below",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.moveEditorToNextGroup",
        category: Some("View"),
        title: "Move Editor into Next Group",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.moveEditorToPreviousGroup",
        category: Some("View"),
        title: "Move Editor into Previous Group",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.moveEditorToFirstGroup",
        category: Some("View"),
        title: "Move Editor into First Group",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.moveEditorToLastGroup",
        category: Some("View"),
        title: "Move Editor into Last Group",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.moveEditorToLeftGroup",
        category: Some("View"),
        title: "Move Editor into Left Group",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.moveEditorToRightGroup",
        category: Some("View"),
        title: "Move Editor into Right Group",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.moveEditorToAboveGroup",
        category: Some("View"),
        title: "Move Editor into Group Above",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.moveEditorToBelowGroup",
        category: Some("View"),
        title: "Move Editor into Group Below",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.moveActiveEditorGroupLeft",
        category: Some("View"),
        title: "Move Editor Group Left",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.moveActiveEditorGroupRight",
        category: Some("View"),
        title: "Move Editor Group Right",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.moveActiveEditorGroupUp",
        category: Some("View"),
        title: "Move Editor Group Up",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.moveActiveEditorGroupDown",
        category: Some("View"),
        title: "Move Editor Group Down",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.joinTwoGroups",
        category: Some("View"),
        title: "Join Editor Group with Next Group",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.joinAllGroups",
        category: Some("View"),
        title: "Join All Editor Groups",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.evenEditorWidths",
        category: Some("View"),
        title: "Reset Editor Group Sizes",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.toggleEditorGroupLayout",
        category: None,
        title: "Toggle Vertical/Horizontal Editor Layout",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.toggleMaximizeEditorGroup",
        category: Some("View"),
        title: "Toggle Maximize Editor Group",
        shown: Shown::SeveralGroups,
    },
    PaletteCommand {
        id: "workbench.action.closeWindow",
        category: None,
        title: "Close Window",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.openGlobalKeybindings",
        category: Some("Preferences"),
        title: "Open Keyboard Shortcuts",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.openSettingsJson",
        category: Some("Preferences"),
        title: "Open User Settings (JSON)",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.openGlobalKeybindingsFile",
        category: Some("Preferences"),
        title: "Open Keyboard Shortcuts (JSON)",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.toggleSidebarVisibility",
        category: Some("View"),
        title: "Toggle Primary Side Bar Visibility",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.files.action.focusOpenEditorsView",
        category: Some("Explorer"),
        title: "Focus on Open Editors View",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.view.explorer",
        category: Some("View"),
        title: "Show Explorer",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.view.search",
        category: Some("View"),
        title: "Show Search",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.findInFiles",
        category: Some("Search"),
        title: "Find in Files",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.quickTextSearch",
        category: Some("Search"),
        title: "Quick Search",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.replaceInFiles",
        category: Some("Search"),
        title: "Replace in Files",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "toggleSearchCaseSensitive",
        category: Some("Search"),
        title: "Toggle Case Sensitive",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "toggleSearchWholeWord",
        category: Some("Search"),
        title: "Toggle Whole Word",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "toggleSearchRegex",
        category: Some("Search"),
        title: "Toggle Regex",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "toggleSearchPreserveCase",
        category: Some("Search"),
        title: "Toggle Preserve Case",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.search.toggleQueryDetails",
        category: Some("Search"),
        title: "Toggle Search Details",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "search.action.focusNextSearchResult",
        category: Some("Search"),
        title: "Focus Next Search Result",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "search.action.focusPreviousSearchResult",
        category: Some("Search"),
        title: "Focus Previous Search Result",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "search.action.refreshSearchResults",
        category: Some("Search"),
        title: "Refresh",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "search.action.clearSearchResults",
        category: Some("Search"),
        title: "Clear Search Results",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "search.action.collapseSearchResults",
        category: Some("Search"),
        title: "Collapse All",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "search.action.expandSearchResults",
        category: Some("Search"),
        title: "Expand All",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "search.action.viewAsTree",
        category: Some("Search"),
        title: "View as Tree",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "search.action.viewAsList",
        category: Some("Search"),
        title: "View as List",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "search.action.focusSearchList",
        category: Some("Search"),
        title: "Focus List",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "search.action.openNewEditor",
        category: Some("Search Editor"),
        title: "New Search Editor",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "search.action.openInEditor",
        category: Some("Search Editor"),
        title: "Open Results in Editor",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "rerunSearchEditorSearch",
        category: Some("Search Editor"),
        title: "Search Again",
        shown: Shown::SearchEditor,
    },
    PaletteCommand {
        id: "search.action.focusQueryEditorWidget",
        category: Some("Search Editor"),
        title: "Focus Search Editor Input",
        shown: Shown::SearchEditor,
    },
    PaletteCommand {
        id: "toggleSearchEditorCaseSensitive",
        category: Some("Search Editor"),
        title: "Toggle Match Case",
        shown: Shown::SearchEditor,
    },
    PaletteCommand {
        id: "toggleSearchEditorWholeWord",
        category: Some("Search Editor"),
        title: "Toggle Match Whole Word",
        shown: Shown::SearchEditor,
    },
    PaletteCommand {
        id: "toggleSearchEditorRegex",
        category: Some("Search Editor"),
        title: "Toggle Use Regular Expression",
        shown: Shown::SearchEditor,
    },
    PaletteCommand {
        id: "toggleSearchEditorContextLines",
        category: Some("Search Editor"),
        title: "Toggle Context Lines",
        shown: Shown::SearchEditor,
    },
    PaletteCommand {
        id: "increaseSearchEditorContextLines",
        category: Some("Search Editor"),
        title: "Increase Context Lines",
        shown: Shown::SearchEditor,
    },
    PaletteCommand {
        id: "decreaseSearchEditorContextLines",
        category: Some("Search Editor"),
        title: "Decrease Context Lines",
        shown: Shown::SearchEditor,
    },
    PaletteCommand {
        id: "workbench.action.focusSideBar",
        category: Some("View"),
        title: "Focus into Primary Side Bar",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.togglePanel",
        category: Some("View"),
        title: "Toggle Panel Visibility",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.closePanel",
        category: Some("View"),
        title: "Hide Panel",
        shown: Shown::PanelVisible,
    },
    PaletteCommand {
        id: "workbench.action.toggleMaximizedPanel",
        category: Some("View"),
        title: "Toggle Maximized Panel",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.toggleCenteredLayout",
        category: Some("View"),
        title: "Toggle Centered Layout",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.toggleFullScreen",
        category: Some("View"),
        title: "Toggle Full Screen",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.toggleZenMode",
        category: Some("View"),
        title: "Toggle Zen Mode",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.positionPanelLeft",
        category: Some("View"),
        title: "Move Panel Left",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.positionPanelRight",
        category: Some("View"),
        title: "Move Panel Right",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.positionPanelBottom",
        category: Some("View"),
        title: "Move Panel To Bottom",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.positionPanelTop",
        category: Some("View"),
        title: "Move Panel To Top",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.toggleSidebarPosition",
        category: Some("View"),
        title: "Toggle Primary Side Bar Position",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.toggleStatusbarVisibility",
        category: Some("View"),
        title: "Toggle Status Bar Visibility",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "notifications.showList",
        category: Some("Notifications"),
        title: "Show Notifications",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "notifications.hideList",
        category: Some("Notifications"),
        title: "Hide Notifications",
        shown: Shown::NotificationCenterVisible,
    },
    PaletteCommand {
        id: "notifications.clearAll",
        category: Some("Notifications"),
        title: "Clear All Notifications",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "notification.acceptPrimaryAction",
        category: Some("Notifications"),
        title: "Accept Notification Primary Action",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "notifications.toggleDoNotDisturbMode",
        category: Some("Notifications"),
        title: "Toggle Do Not Disturb Mode",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "notifications.focusToasts",
        category: Some("Notifications"),
        title: "Focus Notification Toast",
        shown: Shown::NotificationToastsVisible,
    },
    PaletteCommand {
        id: "workbench.action.editor.changeEOL",
        category: None,
        title: "Change End of Line Sequence",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.editor.changeEncoding",
        category: None,
        title: "Change File Encoding",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.editor.changeLanguageMode",
        category: None,
        title: "Change Language Mode",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.quickOpen",
        category: None,
        title: "Go to File...",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.gotoLine",
        category: None,
        title: "Go to Line/Column...",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "actions.find",
        category: None,
        title: "Find",
        shown: Shown::Editor,
    },
    PaletteCommand {
        id: "editor.action.startFindReplaceAction",
        category: None,
        title: "Replace",
        shown: Shown::Editor,
    },
    PaletteCommand {
        id: "editor.actions.findWithArgs",
        category: None,
        title: "Find with Arguments",
        shown: Shown::Editor,
    },
    PaletteCommand {
        id: "actions.findWithSelection",
        category: None,
        title: "Find with Selection",
        shown: Shown::Editor,
    },
    PaletteCommand {
        id: "editor.action.nextMatchFindAction",
        category: None,
        title: "Find Next",
        shown: Shown::Editor,
    },
    PaletteCommand {
        id: "editor.action.previousMatchFindAction",
        category: None,
        title: "Find Previous",
        shown: Shown::Editor,
    },
    PaletteCommand {
        id: "editor.action.nextSelectionMatchFindAction",
        category: None,
        title: "Find Next Selection",
        shown: Shown::Editor,
    },
    PaletteCommand {
        id: "editor.action.previousSelectionMatchFindAction",
        category: None,
        title: "Find Previous Selection",
        shown: Shown::Editor,
    },
    PaletteCommand {
        id: "workbench.action.showEditorsInActiveGroup",
        category: Some("View"),
        title: "Show Editors in Active Group By Most Recently Used",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.showAllEditorsByMostRecentlyUsed",
        category: Some("View"),
        title: "Show All Editors By Most Recently Used",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.quickOpenPreviousRecentlyUsedEditor",
        category: Some("View"),
        title: "Quick Open Previous Recently Used Editor",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.openView",
        category: Some("View"),
        title: "Open View",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.openRecent",
        category: Some("File"),
        title: "Open Recent...",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.gotoSymbol",
        category: None,
        title: "Go to Symbol in Editor...",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.showCommands",
        category: None,
        title: "Show All Commands",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "workbench.action.clearCommandHistory",
        category: None,
        title: "Clear Command History",
        shown: Shown::Always,
    },
    PaletteCommand {
        id: "markdown.showPreview",
        category: Some("Markdown"),
        title: "Open Preview",
        shown: Shown::MarkdownText,
    },
    PaletteCommand {
        id: "markdown.showPreviewToSide",
        category: Some("Markdown"),
        title: "Open Preview to the Side",
        shown: Shown::MarkdownText,
    },
    PaletteCommand {
        id: "markdown.showLockedPreviewToSide",
        category: Some("Markdown"),
        title: "Open Locked Preview to the Side",
        shown: Shown::MarkdownText,
    },
    PaletteCommand {
        id: "imagePreview.zoomIn",
        category: Some("Image Preview"),
        title: "Zoom In",
        shown: Shown::Image,
    },
    PaletteCommand {
        id: "imagePreview.zoomOut",
        category: Some("Image Preview"),
        title: "Zoom Out",
        shown: Shown::Image,
    },
    PaletteCommand {
        id: "imagePreview.selectZoomLevel",
        category: Some("Image Preview"),
        title: "Select Zoom Level",
        shown: Shown::Image,
    },
    PaletteCommand {
        id: "imagePreview.reopenAsText",
        category: Some("Image Preview"),
        title: "Reopen as Source Text",
        shown: Shown::SvgImage,
    },
    PaletteCommand {
        id: "imagePreview.reopenAsPreview",
        category: Some("Image Preview"),
        title: "Reopen as Image Preview",
        shown: Shown::SvgText,
    },
    PaletteCommand {
        id: "markdown.showSource",
        category: Some("Markdown"),
        title: "Open Source File",
        shown: Shown::MarkdownPreview,
    },
    PaletteCommand {
        id: "markdown.reopenAsPreview",
        category: Some("Markdown"),
        title: "Open as Preview",
        shown: Shown::MarkdownText,
    },
    PaletteCommand {
        id: "markdown.reopenAsSource",
        category: Some("Markdown"),
        title: "Reopen as source file",
        shown: Shown::MarkdownInPlace,
    },
    PaletteCommand {
        id: "markdown.togglePreview",
        category: Some("Markdown"),
        title: "Toggle Preview",
        shown: Shown::MarkdownFile,
    },
    PaletteCommand {
        id: "markdown.preview.refresh",
        category: Some("Markdown"),
        title: "Refresh Preview",
        shown: Shown::MarkdownAny,
    },
    PaletteCommand {
        id: "markdown.preview.toggleLock",
        category: Some("Markdown"),
        title: "Toggle Preview Locking",
        shown: Shown::MarkdownPreview,
    },
];

/// A command that matched: which, where its label matches, and how recently it was used.
#[derive(Debug, Clone, PartialEq)]
pub struct CommandMatch {
    pub command: &'static PaletteCommand,
    pub label: String,
    pub highlights: Vec<std::ops::Range<usize>>,
    pub used: Option<u64>,
}

/// `_getPicks`: the commands whose labels match the text, or whose id it is; the ones used
/// before first, the last first, then by name.
pub fn match_commands(
    commands: &[&'static PaletteCommand],
    text: &str,
    used: impl Fn(&str) -> Option<u64>,
) -> Vec<CommandMatch> {
    let text = text.trim();
    let query = prepare_query(text);
    let mut scorer = Scorer::new();
    let mut found: Vec<CommandMatch> = commands
        .iter()
        .filter_map(|command| {
            let label = command.label();
            let highlights = if query.normalized.is_empty() {
                Vec::new()
            } else if let Some((_, positions)) =
                scorer.score_fuzzy(&label, &query.normalized, false)
            {
                ranges(&positions)
            } else if text == command.id {
                Vec::new()
            } else {
                return None;
            };
            Some(CommandMatch {
                command,
                label,
                highlights,
                used: used(command.id),
            })
        })
        .collect();
    found.sort_by(|a, b| match (a.used, b.used) {
        (Some(a), Some(b)) => b.cmp(&a),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => by_name(&a.label, &b.label),
    });
    found
}

/// `localeCompare`: letters before case.
fn by_name(a: &str, b: &str) -> Ordering {
    a.to_lowercase()
        .cmp(&b.to_lowercase())
        .then_with(|| b.cmp(a))
}

fn is_svg(doc: &Document) -> bool {
    doc.path.as_deref().is_some_and(is_svg_file)
}

fn ranges(positions: &[usize]) -> Vec<std::ops::Range<usize>> {
    let mut out: Vec<std::ops::Range<usize>> = Vec::new();
    for &at in positions {
        match out.last_mut() {
            Some(last) if last.end == at => last.end = at + 1,
            _ => out.push(at..at + 1),
        }
    }
    out
}

impl Shell {
    /// `workbench.action.showCommands`: quick access with `>`, and the text it had with
    /// `workbench.commandPalette.preserveInput`, selected.
    pub fn show_commands(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let kept = if self.settings.quick_open.command_palette_preserve_input {
            self.last_command_palette.clone()
        } else {
            String::new()
        };
        self.quick_access(&format!("{COMMANDS_PREFIX}{kept}"), window, cx);
        if let Some(input) = &self.quick_input {
            let start = COMMANDS_PREFIX.len();
            let end = start + kept.chars().count();
            input.pick.update(cx, |pick, cx| {
                pick.field
                    .update(cx, |field, cx| field.select_chars(start..end, cx))
            });
        }
    }

    /// Whether a command shows in the palette now.
    fn palette_shows(&self, shown: Shown, cx: &Context<Self>) -> bool {
        let group = self.editors.active();
        match shown {
            Shown::Always => true,
            Shown::Editor => self.active_view().is_some(),
            Shown::Folding => self
                .active_view()
                .is_some_and(|view| view.read(cx).editor.options().folding),
            Shown::Workspace => self.workspace.is_some(),
            Shown::SearchEditor => self.active_search_editor().is_some(),
            Shown::MarkdownText => self
                .active_text_doc()
                .is_some_and(|doc| is_markdown(doc.language_id)),
            Shown::MarkdownInPlace => {
                self.palette_shows(Shown::MarkdownPreview, cx)
                    && self.palette_shows(Shown::MarkdownFile, cx)
            }
            Shown::MarkdownFile => self
                .active_doc()
                .is_some_and(|doc| doc.preview.is_none() && is_markdown(doc.language_id)),
            Shown::MarkdownAny => {
                self.palette_shows(Shown::MarkdownText, cx)
                    || self.palette_shows(Shown::MarkdownPreview, cx)
            }
            Shown::MarkdownPreview => {
                matches!(self.active_pane(), Some(PaneContent::Markdown(_)))
            }
            Shown::Image => self
                .active_pane()
                .is_some_and(|pane| pane.image().is_some()),
            Shown::SvgImage => {
                self.palette_shows(Shown::Image, cx) && self.active_doc().is_some_and(is_svg)
            }
            Shown::SvgText => self.active_text_doc().is_some_and(is_svg),
            Shown::PreviewEditors => self.settings.editors.enable_preview,
            Shown::NotificationCenterVisible => self.notifications.read(cx).center_visible,
            Shown::NotificationToastsVisible => self.notifications.read(cx).toasts_visible(),
            Shown::NotLastInGroup => group
                .model
                .active_index()
                .is_some_and(|index| index + 1 < group.model.count()),
            Shown::GroupNotEmpty => !group.model.is_empty(),
            Shown::CanGoBack => self.editors.history.can_go_back(),
            Shown::CanGoForward => self.editors.history.can_go_forward(),
            Shown::SeveralGroups => self.editors.groups.len() > 1,
            Shown::PanelVisible => !self.layout.panel_hidden,
        }
    }

    /// The text after `>` changed.
    pub(crate) fn commands_changed(&mut self, text: &str, cx: &mut Context<Self>) {
        self.last_command_palette = text.to_owned();
        let shown: Vec<&'static PaletteCommand> = PALETTE
            .iter()
            .filter(|command| self.palette_shows(command.shown, cx))
            .collect();
        let history = &self.command_history;
        let found = match_commands(&shown, text, |id| history.peek(id));
        let Some(input) = &mut self.quick_input else {
            return;
        };
        let Purpose::QuickAccess(access) = &mut input.purpose else {
            return;
        };
        let mut items = Vec::new();
        let mut labels = std::collections::HashMap::new();
        for found in &found {
            *labels.entry(found.label.as_str()).or_insert(0) += 1;
        }
        for (row, command) in found.iter().enumerate() {
            let mut item = QuickItem::new(command.label.clone()).with_keys(keymap::label_for(
                command.command.id,
                &access.key_context,
                cx,
            ));
            item.highlights = command.highlights.clone();
            // Commands with the same label show their ids.
            if labels[command.label.as_str()] > 1 {
                item = item.with_description(command.command.id);
            }
            if command.used.is_some() {
                if row == 0 {
                    item.separator = Some("recently used".to_owned());
                }
                item = item.with_button(QuickButton {
                    icon: icons::CLOSE,
                    tooltip: "Remove from Recently Used",
                    always_visible: false,
                });
            } else if row > 0 && found[row - 1].used.is_some() {
                item.separator = Some("other commands".to_owned());
            }
            items.push(item);
        }
        access.commands = found.iter().map(|found| found.command.id).collect();
        let pick = input.pick.clone();
        pick.update(cx, |pick, cx| pick.set_items(items, cx));
    }

    /// Enter: the command goes into the history, the pick closes, and the command runs where
    /// the focus goes back to; an editor command in the active editor.
    pub(crate) fn command_accepted(
        &mut self,
        item: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(id) = self.command_of_row(item) else {
            return;
        };
        let limit = self.settings.quick_open.command_palette_history;
        self.command_history.push(id, limit);
        self.save_command_history();
        self.close_quick_pick(false, window, cx);
        let in_editor = !matches!(commands::find(id), Some(Command::Window(_)) | None);
        if in_editor && self.active_view().is_some() {
            self.focus_active_editor(window, cx);
        }
        let run = RunCommand {
            id: id.to_owned(),
            args: Value::Null,
        };
        window.dispatch_action(Box::new(run), cx);
    }

    /// A row's button: the command leaves the history.
    pub(crate) fn command_button(&mut self, item: usize, cx: &mut Context<Self>) {
        let Some(id) = self.command_of_row(item) else {
            return;
        };
        self.command_history.remove(id);
        self.save_command_history();
        let text = self.last_command_palette.clone();
        self.commands_changed(&text, cx);
    }

    fn command_of_row(&self, item: usize) -> Option<&'static str> {
        let input = self.quick_input.as_ref()?;
        let Purpose::QuickAccess(access) = &input.purpose else {
            return None;
        };
        access.commands.get(item).copied()
    }

    fn save_command_history(&self) {
        if let Some(store) = &self.store
            && let Err(err) = store.save_command_history(&self.command_history)
        {
            eprintln!("could not save the commands used: {err}");
        }
    }

    /// `workbench.action.clearCommandHistory`: after a yes, the palette forgets the commands
    /// used.
    pub fn clear_command_history(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.settings.quick_open.command_palette_history == 0 {
            return;
        }
        cx.spawn_in(window, async move |shell, cx| {
            let answer = files::ask(
                cx,
                "Do you want to clear the history of recently used commands?",
                Some("This action is irreversible!"),
                &["Clear", "Cancel"],
            )
            .await;
            if answer == 0 {
                let _ = shell.update(cx, |shell, _| {
                    shell.command_history = state::CommandHistory::default();
                    shell.save_command_history();
                });
            }
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;
    use std::sync::Arc;

    use gpui::{Entity, TestAppContext, VisualTestContext};
    use state::StateStore;
    use tempfile::{TempDir, tempdir};

    use super::*;

    fn command(id: &str) -> &'static PaletteCommand {
        PALETTE.iter().find(|command| command.id == id).unwrap()
    }

    fn labels(found: &[CommandMatch]) -> Vec<String> {
        found.iter().map(|found| found.label.clone()).collect()
    }

    #[test]
    fn labels_are_category_and_title() {
        assert_eq!(
            command("workbench.action.splitEditor").label(),
            "View: Split Editor"
        );
        assert_eq!(
            command("workbench.action.gotoLine").label(),
            "Go to Line/Column..."
        );
        // Every command of the palette is one there is.
        for entry in PALETTE {
            assert!(
                commands::find(entry.id).is_some()
                    || crate::find_widget::FIND_COMMANDS
                        .iter()
                        .any(|(id, _)| *id == entry.id),
                "{}",
                entry.id
            );
        }
    }

    #[test]
    fn used_commands_come_first_the_last_first_then_the_rest_by_name() {
        let commands = [
            command("workbench.action.splitEditor"),
            command("workbench.action.closeAllEditors"),
            command("workbench.action.files.save"),
            command("workbench.action.gotoLine"),
        ];
        let used = |id: &str| match id {
            "workbench.action.files.save" => Some(1),
            "workbench.action.splitEditor" => Some(2),
            _ => None,
        };
        assert_eq!(
            labels(&match_commands(&commands, "", used)),
            [
                "View: Split Editor",
                "File: Save",
                "Go to Line/Column...",
                "View: Close All Editors"
            ]
        );
    }

    #[test]
    fn the_text_matches_the_label_or_is_the_id() {
        let commands = [
            command("workbench.action.splitEditor"),
            command("workbench.action.closeAllEditors"),
        ];
        let found = match_commands(&commands, "split", |_| None);
        assert_eq!(labels(&found), ["View: Split Editor"]);
        assert_eq!(found[0].highlights, vec![6..11]);
        let found = match_commands(&commands, "workbench.action.closeAllEditors", |_| None);
        assert_eq!(labels(&found), ["View: Close All Editors"]);
    }

    struct Setup {
        user: TempDir,
    }

    fn start<'a>(
        cx: &'a mut TestAppContext,
        setup: &Setup,
        text: Option<&str>,
    ) -> (Entity<Shell>, &'a mut VisualTestContext) {
        cx.update(crate::keymap::install);
        let user = setup.user.path().to_owned();
        let text = text.map(str::to_owned);
        let (shell, cx) = cx.add_window_view(move |window, cx| {
            let store = Rc::new(StateStore::open(&user).unwrap());
            let mut shell = Shell::new(Arc::new(backend::LocalBackend), Some(store), window, cx);
            if let Some(text) = &text {
                shell.show_text(text, window, cx);
            }
            shell
        });
        cx.run_until_parked();
        (shell, cx)
    }

    fn shown(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Vec<String> {
        shell.read_with(cx, |shell, cx| {
            let pick = shell.quick_input.as_ref().unwrap().pick.read(cx);
            pick.shown_labels().iter().map(|s| s.to_string()).collect()
        })
    }

    fn separators(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Vec<(usize, String)> {
        shell.read_with(cx, |shell, cx| {
            let pick = shell.quick_input.as_ref().unwrap().pick.read(cx);
            pick.shown_separators()
                .into_iter()
                .map(|(row, label)| (row, label.to_owned()))
                .collect()
        })
    }

    fn keys_of(shell: &Entity<Shell>, label: &str, cx: &mut VisualTestContext) -> Option<String> {
        shell.read_with(cx, |shell, cx| {
            let pick = shell.quick_input.as_ref().unwrap().pick.read(cx);
            let item = pick.items().iter().find(|item| item.label == label)?;
            item.keys.clone()
        })
    }

    #[gpui::test]
    fn ctrl_shift_p_lists_the_commands_by_name_with_their_keys(cx: &mut TestAppContext) {
        let setup = Setup {
            user: tempdir().unwrap(),
        };
        let (shell, cx) = start(cx, &setup, Some("text"));
        cx.simulate_keystrokes("ctrl-shift-p");
        cx.run_until_parked();
        let text = shell.read_with(cx, |shell, cx| {
            shell.quick_input.as_ref().unwrap().pick.read(cx).text(cx)
        });
        assert_eq!(text, ">");
        let shown = shown(&shell, cx);
        let mut sorted = shown.clone();
        sorted.sort_by(|a, b| by_name(a, b));
        assert_eq!(shown, sorted);
        assert!(shown.contains(&"Fold All".to_owned()));
        assert_eq!(
            keys_of(&shell, "Go to Line/Column...", cx).as_deref(),
            Some("Ctrl+G")
        );
        assert_eq!(separators(&shell, cx), []);
    }

    #[gpui::test]
    fn editor_commands_show_only_with_an_editor(cx: &mut TestAppContext) {
        let setup = Setup {
            user: tempdir().unwrap(),
        };
        let (shell, cx) = start(cx, &setup, None);
        cx.simulate_keystrokes("f1");
        cx.run_until_parked();
        let shown = shown(&shell, cx);
        assert!(!shown.contains(&"Fold All".to_owned()));
        assert!(shown.contains(&"View: Split Editor".to_owned()));
    }

    #[gpui::test]
    fn a_command_run_from_the_palette_comes_first_next_time_and_after_a_restart(
        cx: &mut TestAppContext,
    ) {
        let setup = Setup {
            user: tempdir().unwrap(),
        };
        let (shell, cx) = start(cx, &setup, Some("text"));
        cx.simulate_keystrokes("ctrl-shift-p");
        cx.simulate_input("split editor");
        cx.run_until_parked();
        assert_eq!(shown(&shell, cx)[0], "View: Split Editor");
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        shell.read_with(cx, |shell, _| assert_eq!(shell.editors.groups.len(), 2));
        cx.simulate_keystrokes("ctrl-shift-p");
        cx.run_until_parked();
        assert_eq!(shown(&shell, cx)[0], "View: Split Editor");
        assert_eq!(
            separators(&shell, cx),
            [
                (0, "recently used".to_owned()),
                (1, "other commands".to_owned())
            ]
        );
        // In the store, for the next start.
        let kept = shell.read_with(cx, |shell, _| {
            shell
                .store
                .as_ref()
                .unwrap()
                .load_command_history()
                .unwrap()
        });
        assert!(kept.peek("workbench.action.splitEditor").is_some());
        // The row's button takes it out again.
        cx.update(|_, cx| shell.update(cx, |shell, cx| shell.command_button(0, cx)));
        cx.run_until_parked();
        assert_eq!(separators(&shell, cx), []);
    }

    #[gpui::test]
    fn clear_command_history_asks_first(cx: &mut TestAppContext) {
        let setup = Setup {
            user: tempdir().unwrap(),
        };
        let (shell, cx) = start(cx, &setup, Some("text"));
        shell.update(cx, |shell, _| {
            shell
                .command_history
                .push("workbench.action.splitEditor", 50)
        });
        cx.update(|window, cx| {
            shell.update(cx, |shell, cx| shell.clear_command_history(window, cx))
        });
        cx.run_until_parked();
        cx.simulate_prompt_answer("Cancel");
        cx.run_until_parked();
        shell.read_with(cx, |shell, _| {
            assert!(
                shell
                    .command_history
                    .peek("workbench.action.splitEditor")
                    .is_some()
            )
        });
        cx.update(|window, cx| {
            shell.update(cx, |shell, cx| shell.clear_command_history(window, cx))
        });
        cx.run_until_parked();
        cx.simulate_prompt_answer("Clear");
        cx.run_until_parked();
        shell.read_with(cx, |shell, _| {
            assert!(
                shell
                    .command_history
                    .peek("workbench.action.splitEditor")
                    .is_none()
            )
        });
    }

    #[gpui::test]
    fn help_shows_the_keys_of_each_provider(cx: &mut TestAppContext) {
        let setup = Setup {
            user: tempdir().unwrap(),
        };
        let (shell, cx) = start(cx, &setup, Some("text"));
        cx.simulate_keystrokes("ctrl-p");
        cx.simulate_input("?");
        cx.run_until_parked();
        assert_eq!(keys_of(&shell, ">", cx).as_deref(), Some("Ctrl+Shift+P"));
        assert_eq!(keys_of(&shell, "@", cx).as_deref(), Some("Ctrl+Shift+O"));
        // Ctrl+E opens Go to File too, but Ctrl+P is its key.
        assert_eq!(keys_of(&shell, "…", cx).as_deref(), Some("Ctrl+P"));
        // `@:` has no command of its own.
        assert_eq!(keys_of(&shell, "@:", cx), None);
    }
}
