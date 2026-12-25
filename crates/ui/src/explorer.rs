//! The explorer in the side bar: the workspace folder as a tree with the icons of the icon theme,
//! or, without a folder, VS Code's "You have not yet opened a folder." with an Open Folder button
//! (`explorerViewlet.ts`, `emptyView.ts`). A click on a folder opens or closes it, a click on a
//! file opens it in the editor. Changes other programs make show within a second: the folder is
//! watched (`files.watcherExclude`) and the folders that changed are listed again
//! (`explorerService.ts` `onDidRunOperation`/`onDidFilesChange`). The tree is VS Code's: its order (`sort.rs`), what it hides
//! (`search::exclude`), nested files (`nesting.rs`) and compact folders (`tree.rs`).
//!
//! Sizes from VS Code 1.150.0: the view's title 35 px high, 20 px in, in 11 px capitals
//! (`paneviewlet.css`, `compositepart.css`); the folder's header 22 px (`paneview.css`); rows of
//! 22 px (`explorerView.ts` `ITEM_HEIGHT`), indented 8 px and 8 more per level
//! (`abstractTree.ts`, `workbench.tree.indent`), with a 16 px twistie that has 6 px after it and
//! is drawn 3 px to the right (`tree.css`), then the 16 px icon with 6 px after it
//! (`iconlabel.css`). The empty view's content is 20 px in, each part 13 px (1em) below the last
//! (`views.css`); its button at most 300 px wide, 4 px padding around 18 px of text, rounded 4 px
//! (`button.css`). The rows scroll, and only those in view are drawn; the scrollbar is 10 px
//! wide and shows while the mouse is over the list (`listWidget.ts`, `scrollableElement.ts`).
//! The keyboard moves as VS Code's lists do (`listCommands.ts`); the selection is
//! `selection.rs`. The folder's header has Refresh and Collapse Folders, shown while the mouse is
//! over the explorer or it has the keyboard: 16 px icons with 2 px around them, 4 px apart, 8 px
//! from the right (`paneview.css`).

pub(crate) mod dnd;
mod edit;
mod find;
mod menu;
mod names;
mod nesting;
pub(crate) mod open_editors;
pub(crate) mod operations;
mod selection;
pub(crate) mod sort;
mod tree;
mod undo;

use std::cell::Cell;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use backend::{Backend, ChangeKind, FileChange, FileError};
use editor::Scrollbar;
use gpui::{
    App, Context, EventEmitter, FocusHandle, Focusable, IntoElement, KeyContext, Modifiers,
    MouseButton, Render, ScrollEvent, SharedString, Task, Window, canvas, div, prelude::*, px,
    rgba, svg,
};
use settings::Settings;
use theme::ItemKind;

use crate::active_theme;
use crate::file_icons::{self, ICON_SIZE};
use crate::icons;
use crate::keymap::RunCommand;
use crate::text_field;
pub use menu::path_label;
use nesting::Nester;
use search::exclude::Excludes;
use selection::{Selection, index_of};
use sort::SortOptions;
use tree::{Row, Tree, View};

const TITLE_HEIGHT: f32 = 35.0;
const TITLE_PADDING: f32 = 20.0;
const HEADER_HEIGHT: f32 = 22.0;
pub const ROW_HEIGHT: f32 = 22.0;
const INDENT: f32 = 8.0;
const TWISTIE_WIDTH: f32 = 16.0;
const TWISTIE_GAP: f32 = 6.0;
/// `tree.css` draws the twistie 3 px right of its place (`transform: translateX(3px)`).
const TWISTIE_SHIFT: f32 = 3.0;
const ICON_GAP: f32 = 6.0;
const SMALL_FONT: f32 = 11.0;
const FONT_SIZE: f32 = 13.0;

/// Patterns of the settings match without case on Windows.
const IGNORE_CASE: bool = cfg!(windows);

/// Lucide's chevrons (`icons/LICENSE-LUCIDE`), as `editor_folding.rs` draws them.
const CHEVRON_RIGHT: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m9 18 6-6-6-6"/></svg>"##;
const CHEVRON_DOWN: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m6 9 6 6 6-6"/></svg>"##;

const WELCOME_PADDING: f32 = 20.0;
const WELCOME_GAP: f32 = 13.0;
const BUTTON_MAX_WIDTH: f32 = 300.0;
const BUTTON_HEIGHT: f32 = 26.0;
const BUTTON_RADIUS: f32 = 4.0;
const SCROLLBAR_WIDTH: f32 = 10.0;
const ACTION_PADDING: f32 = 2.0;
const ACTION_GAP: f32 = 4.0;
const ACTIONS_RIGHT: f32 = 8.0;
const ACTION_RADIUS: f32 = 5.0;
/// The list's group, for what shows while the mouse is over it.
const LIST_GROUP: &str = "explorer-list";
const EXPLORER_GROUP: &str = "explorer";

/// The commands [`Explorer::run`] knows.
pub const EXPLORER_COMMANDS: &[&str] = &[
    "list.focusDown",
    "list.focusAnyDown",
    "list.focusUp",
    "list.focusAnyUp",
    "list.focusPageDown",
    "list.focusPageUp",
    "list.focusFirst",
    "list.focusAnyFirst",
    "list.focusLast",
    "list.focusAnyLast",
    "list.expandSelectionDown",
    "list.expandSelectionUp",
    "list.selectAll",
    "list.clear",
    "list.toggleSelection",
    "list.collapseAll",
    "list.collapse",
    "list.expand",
    "list.select",
    "list.toggleExpand",
    "explorer.openAndPassFocus",
    "filesExplorer.openFilePreserveFocus",
    "workbench.files.action.collapseExplorerFolders",
    "workbench.files.action.refreshFilesExplorer",
    "explorer.newFile",
    "explorer.newFolder",
    "renameFile",
    "moveFileToTrash",
    "deleteFile",
    "filesExplorer.cut",
    "filesExplorer.copy",
    "filesExplorer.paste",
    "filesExplorer.cancelCut",
    "revealFileInOS",
    "copyFilePath",
    "copyRelativeFilePath",
    "undo",
    "redo",
    "list.find",
    "list.closeFind",
];

/// The name of the row a new file or folder is named in.
const NEW_ROW: &str = "\u{1}new";

/// What the explorer asks of the window.
pub enum ExplorerEvent {
    /// A file was clicked, or chosen with the keyboard. `focus_editor`: whether the keyboard
    /// goes to the editor, or stays in the explorer.
    OpenFile { path: PathBuf, focus_editor: bool },
    /// The Open Folder button was clicked.
    OpenFolder,
    /// Other programs changed files in the folder.
    Changed(Vec<FileChange>),
    /// The folder shown could not be read.
    NotRead(PathBuf, FileError),
    /// Changes in the folder, or in a part of it, do not come in any more.
    NotWatched(FileError),
    /// The explorer moved or renamed a file or folder.
    Moved { from: PathBuf, to: PathBuf },
    /// The explorer deleted these files and folders.
    Deleted(Vec<PathBuf>),
    /// A row of the Open Editors view was clicked, or chosen with the keyboard.
    OpenEditor {
        group: crate::editors::part::GroupId,
        doc: crate::editors::part::DocId,
        focus_editor: bool,
    },
    /// The close action of a row of the Open Editors view, or a middle-click on it.
    CloseEditor {
        group: crate::editors::part::GroupId,
        doc: crate::editors::part::DocId,
    },
    /// The unpin action of a pinned row of the Open Editors view.
    UnpinEditor {
        group: crate::editors::part::GroupId,
        doc: crate::editors::part::DocId,
    },
    /// The close action of a group's row of the Open Editors view.
    CloseGroup(crate::editors::part::GroupId),
    /// A right-click on a row of the Open Editors view: the tab's menu.
    EditorMenu {
        group: crate::editors::part::GroupId,
        doc: crate::editors::part::DocId,
        position: gpui::Point<gpui::Pixels>,
    },
    /// An action of the Open Editors view's header runs this command.
    Run(&'static str),
    /// A right-click asks for this menu where the mouse is.
    ContextMenu {
        position: gpui::Point<gpui::Pixels>,
        entries: Vec<crate::context_menu::MenuEntry>,
    },
}

/// The settings the rows follow.
struct Options {
    sort: SortOptions,
    compact: bool,
    nester: Option<Nester>,
    nest_expand: bool,
    excludes: Excludes,
    git_ignore: bool,
    /// `explorer.autoReveal` is not off.
    auto_reveal: bool,
    /// `explorer.autoReveal` is on: the open file is also scrolled to.
    reveal_scrolls: bool,
    /// `files.watcherExclude`: what is not watched.
    watcher_exclude: Vec<String>,
    /// `explorer.confirmDelete`
    confirm_delete: bool,
    /// `explorer.incrementalNaming`
    incremental_naming: settings::IncrementalNaming,
    /// `explorer.copyPathSeparator` and `explorer.copyRelativePathSeparator`
    copy_path_separator: settings::PathSeparator,
    copy_relative_path_separator: settings::PathSeparator,
    /// `explorer.enableDragAndDrop` and `explorer.confirmDragAndDrop`
    drag_and_drop: bool,
    confirm_drag_and_drop: bool,
    /// `explorer.enableUndo` and `explorer.confirmUndo`
    enable_undo: bool,
    confirm_undo: settings::UndoConfirm,
}

impl Options {
    fn new(settings: &Settings) -> Self {
        let explorer = &settings.explorer;
        let nesting = &explorer.file_nesting;
        Self {
            sort: SortOptions {
                order: explorer.sort_order,
                lexicographic: explorer.lexicographic,
                reverse: explorer.sort_order_reverse,
            },
            compact: explorer.compact_folders,
            nester: nesting
                .enabled
                .then(|| Nester::new(&nesting.patterns, IGNORE_CASE)),
            nest_expand: nesting.expand,
            excludes: Excludes::new(&settings.files_exclude, IGNORE_CASE),
            git_ignore: explorer.exclude_git_ignore,
            auto_reveal: explorer.auto_reveal != settings::AutoReveal::Off,
            reveal_scrolls: explorer.auto_reveal == settings::AutoReveal::On,
            watcher_exclude: settings.watcher_exclude.patterns(),
            confirm_delete: explorer.confirm_delete,
            incremental_naming: explorer.incremental_naming,
            copy_path_separator: explorer.copy_path_separator,
            copy_relative_path_separator: explorer.copy_relative_path_separator,
            drag_and_drop: explorer.enable_drag_and_drop,
            confirm_drag_and_drop: explorer.confirm_drag_and_drop,
            enable_undo: explorer.enable_undo,
            confirm_undo: explorer.confirm_undo,
        }
    }
}

pub struct Explorer {
    backend: Arc<dyn Backend>,
    /// The Open Editors view above the folder.
    open_editors: open_editors::OpenEditors,
    /// The workspace folder; `None` without one.
    tree: Option<Tree>,
    options: Options,
    /// Folders being listed.
    listing: HashSet<PathBuf>,
    /// Folders that changed while they were being listed: they are listed again after.
    relist: HashSet<PathBuf>,
    /// Watches the folder while it is shown.
    watching: Option<Task<()>>,
    /// What went wrong with the watching before the folder was read.
    not_watched: Option<FileError>,
    /// Whether to watch. Tests turn it on: the test scheduler takes the watcher's thread for
    /// one it does not know unless the test allows parking.
    watches: bool,
    /// The file in the editor.
    open_file: Option<PathBuf>,
    selection: Selection,
    /// The file to scroll to once its row is there.
    pending_reveal: Option<PathBuf>,
    /// How far the rows are scrolled, in pixels. Can be past the end until the folders are
    /// listed, as when it is restored.
    scroll_top: f32,
    /// The height of the list in the last frame, and where it began in the window.
    viewport: Rc<Cell<f32>>,
    list_top: Rc<Cell<gpui::Pixels>>,
    /// The scrollbar's slider being dragged: where the mouse went down, and the scroll then.
    drag: Option<(f32, f32, Scrollbar)>,
    /// A name being typed for a new or renamed item.
    edit: Option<edit::NameEdit>,
    /// What Cut or Copy took.
    clipboard: Option<operations::Clipboard>,
    /// The open files that have unsaved changes.
    unsaved: Vec<PathBuf>,
    /// What the open context menu's commands work on.
    menu_target: Option<Vec<PathBuf>>,
    /// The folder dragged rows would go into, and the wait before it opens.
    drop_target: Option<PathBuf>,
    auto_expand: Option<Task<()>>,
    /// What Ctrl+Z and Ctrl+Y take back and do again.
    undo_stack: undo::UndoStack,
    /// The find box, and what is typed in it.
    find: Option<find::FindBox>,
    find_pattern: String,
    /// The keys typed in the rows for type navigation, and the wait before they are forgotten.
    typed: String,
    typed_clear: Option<Task<()>>,
    focus: FocusHandle,
}

impl EventEmitter<ExplorerEvent> for Explorer {}

impl Focusable for Explorer {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Explorer {
    pub fn new(backend: Arc<dyn Backend>, cx: &mut Context<Self>) -> Explorer {
        Explorer {
            backend,
            open_editors: open_editors::OpenEditors::new(cx.focus_handle()),
            tree: None,
            options: Options::new(&Settings::default()),
            listing: HashSet::new(),
            relist: HashSet::new(),
            watching: None,
            not_watched: None,
            watches: !cfg!(test),
            open_file: None,
            selection: Selection::default(),
            pending_reveal: None,
            scroll_top: 0.0,
            viewport: Rc::new(Cell::new(0.0)),
            list_top: Rc::new(Cell::new(px(0.0))),
            drag: None,
            edit: None,
            clipboard: None,
            unsaved: Vec::new(),
            menu_target: None,
            drop_target: None,
            auto_expand: None,
            undo_stack: undo::UndoStack::default(),
            find: None,
            find_pattern: String::new(),
            typed: String::new(),
            typed_clear: None,
            focus: cx.focus_handle(),
        }
    }

    /// How far the rows are scrolled, to keep for the folder.
    pub fn scroll_top(&self) -> f32 {
        self.scroll_top
    }

    /// The folder shown.
    #[cfg(test)]
    pub fn root(&self) -> Option<&Path> {
        self.tree.as_ref().map(Tree::root)
    }

    /// The rows selected.
    #[cfg(test)]
    pub fn selected(&self) -> &[PathBuf] {
        self.selection.selected()
    }

    /// Follows the settings: the order, what is hidden, nesting and compact folders.
    pub fn set_settings(&mut self, settings: &Settings, cx: &mut Context<Self>) {
        self.open_editors.visible = settings.explorer.open_editors_visible;
        self.open_editors.min_visible = settings.explorer.open_editors_min_visible;
        let git_ignore_on = settings.explorer.exclude_git_ignore && !self.options.git_ignore;
        let options = Options::new(settings);
        let watch_again = options.watcher_exclude != self.options.watcher_exclude;
        self.options = options;
        if watch_again {
            self.watch(cx);
        }
        if git_ignore_on && let Some(tree) = &self.tree {
            // The `.gitignore` files of the folders listed so far.
            let folders: Vec<PathBuf> = self.listed_folders(tree);
            for folder in folders {
                self.read_git_ignore(folder, cx);
            }
        }
        self.list_wanted(cx);
        cx.notify();
    }

    fn listed_folders(&self, tree: &Tree) -> Vec<PathBuf> {
        let mut folders = vec![tree.root().to_owned()];
        folders.extend(
            self.rows()
                .into_iter()
                .filter(|row| row.is_folder && tree.is_listed(&row.path))
                .map(|row| row.path),
        );
        folders
    }

    /// Shows a folder, with the folders below it that were open (`Tree::expanded_relative`), or
    /// none.
    pub fn set_root(
        &mut self,
        root: Option<PathBuf>,
        expanded: &[String],
        scroll_top: f32,
        cx: &mut Context<Self>,
    ) {
        self.tree = root.map(|root| {
            let mut tree = Tree::new(root);
            tree.restore_expanded(expanded);
            tree
        });
        self.listing.clear();
        self.relist.clear();
        self.open_file = None;
        self.selection = Selection::default();
        self.pending_reveal = None;
        self.edit = None;
        self.scroll_top = scroll_top;
        self.watch(cx);
        self.list_wanted(cx);
        cx.notify();
    }

    /// Watches in a test, which has to allow parking.
    #[cfg(test)]
    pub fn watch_in_test(&mut self, cx: &mut Context<Self>) {
        self.watches = true;
        self.watch(cx);
    }

    /// Watches the folder shown, and stops watching the one before.
    fn watch(&mut self, cx: &mut Context<Self>) {
        self.watching = None;
        self.not_watched = None;
        if !self.watches {
            return;
        }
        let Some(tree) = &self.tree else { return };
        let root = tree.root().to_owned();
        let watch = match self.backend.watch(&root, &self.options.watcher_exclude) {
            Ok(watch) => watch,
            Err(err) => {
                eprintln!("could not watch {}: {err}", root.display());
                return;
            }
        };
        self.watching = Some(cx.spawn(async move |explorer, cx| {
            while let Some(changes) = watch.next().await {
                let done = explorer.update(cx, |explorer, cx| match changes {
                    Ok(changes) => explorer.changed(changes, cx),
                    Err(error) if explorer.root_is_listed() => {
                        cx.emit(ExplorerEvent::NotWatched(error));
                    }
                    // Without a connection the folder is not read either, which is said.
                    Err(error) => explorer.not_watched = Some(error),
                });
                if done.is_err() {
                    break;
                }
            }
        }));
    }

    fn root_is_listed(&self) -> bool {
        let tree = self.tree.as_ref();
        tree.is_some_and(|tree| tree.is_listed(tree.root()))
    }

    /// Lists again the folders that other programs changed.
    fn changed(&mut self, changes: Vec<FileChange>, cx: &mut Context<Self>) {
        self.list_changed(&changes, cx);
        cx.emit(ExplorerEvent::Changed(changes));
    }

    /// Lists again the folders where things changed.
    fn list_changed(&mut self, changes: &[FileChange], cx: &mut Context<Self>) {
        let Some(tree) = &mut self.tree else { return };
        for folder in tree.apply_changes(changes) {
            if self.listing.contains(&folder) {
                self.relist.insert(folder);
            } else {
                self.list(folder, cx);
            }
        }
        if self.options.git_ignore {
            for change in changes {
                let Some(folder) = change.path.parent() else {
                    continue;
                };
                if change
                    .path
                    .file_name()
                    .is_none_or(|name| name != ".gitignore")
                {
                    continue;
                }
                if change.kind == ChangeKind::Deleted {
                    if let Some(tree) = &mut self.tree {
                        tree.ignores.set(folder, None);
                    }
                } else {
                    self.read_git_ignore(folder.to_owned(), cx);
                }
            }
        }
        self.forget_rows_gone();
        cx.notify();
    }

    /// The open folders, to keep for the workspace.
    pub fn expanded_relative(&self) -> Vec<String> {
        self.tree
            .as_ref()
            .map(Tree::expanded_relative)
            .unwrap_or_default()
    }

    /// The open files that have unsaved changes: deleting them asks about them.
    pub fn set_unsaved(&mut self, paths: Vec<PathBuf>) {
        self.unsaved = paths;
    }

    /// The file in the editor is shown, selected and scrolled to, as `explorer.autoReveal` says.
    pub fn show_file(&mut self, path: Option<&Path>, cx: &mut Context<Self>) {
        self.open_file = path.map(Path::to_owned);
        if let Some(path) = path
            && let Some(tree) = &self.tree
            && tree.is_listed(path.parent().unwrap_or(path))
            && tree.entry(path).is_none()
            && let Some(folder) = path.parent()
        {
            // A file made since the folder was listed, as by Save As: nothing is watched yet.
            self.list(folder.to_owned(), cx);
        }
        if self.options.auto_reveal
            && let (Some(tree), Some(path)) = (&mut self.tree, path)
            && relative_to(tree.root(), path).is_some()
        {
            tree.reveal(path);
            self.selection.set(path);
            if self.options.reveal_scrolls {
                self.pending_reveal = Some(path.to_owned());
            }
        }
        self.reveal_pending();
        self.list_wanted(cx);
        cx.notify();
    }

    /// `revealInExplorer`: the file is shown, selected and scrolled to, whatever
    /// `explorer.autoReveal` says.
    pub fn reveal_file(&mut self, path: &Path, cx: &mut Context<Self>) {
        if let Some(tree) = &mut self.tree
            && relative_to(tree.root(), path).is_some()
        {
            tree.reveal(path);
            self.selection.set(path);
            self.pending_reveal = Some(path.to_owned());
        }
        self.reveal_pending();
        self.list_wanted(cx);
        cx.notify();
    }

    /// The view of the tree that the settings ask for.
    fn view(&self) -> View<'_> {
        View {
            sort: self.options.sort,
            compact: self.options.compact,
            nester: self.options.nester.as_ref(),
            nest_expand: self.options.nest_expand,
            excludes: &self.options.excludes,
            git_ignore: self.options.git_ignore,
            open_file: self.open_file.as_deref(),
        }
    }

    /// The rows, with the one a new item is named in.
    fn rows(&self) -> Vec<Row> {
        let Some(tree) = &self.tree else {
            return Vec::new();
        };
        let mut rows = tree.rows(&self.view()).rows;
        if let Some(pattern) = self.filter_pattern() {
            rows = find::filtered(rows, pattern);
        }
        if let Some(edit) = &self.edit
            && matches!(
                edit.kind,
                edit::EditKind::NewFile | edit::EditKind::NewFolder
            )
        {
            let parent = rows
                .iter()
                .position(|row| row.chain.iter().any(|(path, _)| *path == edit.parent));
            let (at, depth) = match parent {
                Some(index) => (index + 1, rows[index].depth + 1),
                None => (0, 1),
            };
            let path = edit.parent.join(NEW_ROW);
            rows.insert(
                at,
                Row {
                    chain: vec![(path.clone(), String::new())],
                    path,
                    depth,
                    is_folder: edit.kind == edit::EditKind::NewFolder,
                    expandable: false,
                    expanded: false,
                    nested: false,
                },
            );
        }
        rows
    }

    /// The row that has the text box, if any.
    fn editing(&self, row: &Row) -> bool {
        self.edit.as_ref().is_some_and(|edit| match &edit.kind {
            edit::EditKind::Rename(path) => *path == row.path,
            _ => row.path.file_name().is_some_and(|name| name == NEW_ROW),
        })
    }

    /// Lists what the rows need.
    fn list_wanted(&mut self, cx: &mut Context<Self>) {
        let Some(tree) = &self.tree else { return };
        let wanted = tree.rows(&self.view()).wanted;
        for folder in wanted {
            self.list(folder, cx);
        }
    }

    /// Reads a folder in the background. A folder that cannot be read shows as empty, and is read
    /// again the next time it is opened.
    fn list(&mut self, folder: PathBuf, cx: &mut Context<Self>) {
        if !self.listing.insert(folder.clone()) {
            return;
        }
        let reply = self.backend.list(&folder);
        let listed = cx.background_spawn(reply);
        cx.spawn(async move |explorer, cx| {
            let listed = listed.await;
            let _ = explorer.update(cx, |explorer, cx| {
                explorer.listing.remove(&folder);
                if explorer.relist.remove(&folder) {
                    explorer.list(folder, cx);
                    return;
                }
                let entries = match listed {
                    Ok(entries) => entries,
                    Err(error) => {
                        let tree = explorer.tree.as_ref();
                        if tree.is_some_and(|tree| *tree.root() == folder)
                            && !explorer.root_is_listed()
                        {
                            cx.emit(ExplorerEvent::NotRead(folder, error));
                        }
                        return;
                    }
                };
                let has_git_ignore = entries.iter().any(|entry| entry.name == ".gitignore");
                let Some(tree) = &mut explorer.tree else {
                    return;
                };
                if relative_to(tree.root(), &folder).is_none() {
                    return;
                }
                tree.set_listing(folder.clone(), entries);
                if explorer.root_is_listed() {
                    match explorer.not_watched.take() {
                        // There is one now.
                        Some(FileError::NoConnection(_)) => explorer.watch(cx),
                        Some(error) => cx.emit(ExplorerEvent::NotWatched(error)),
                        None => {}
                    }
                }
                if explorer.options.git_ignore && has_git_ignore {
                    explorer.read_git_ignore(folder, cx);
                }
                explorer.list_wanted(cx);
                explorer.forget_rows_gone();
                explorer.reveal_pending();
                cx.notify();
            });
        })
        .detach();
    }

    /// Reads the `.gitignore` of a folder for `explorer.excludeGitIgnore`.
    fn read_git_ignore(&mut self, folder: PathBuf, cx: &mut Context<Self>) {
        let read = cx.background_spawn(self.backend.read(&folder.join(".gitignore")));
        cx.spawn(async move |explorer, cx| {
            let text = read
                .await
                .ok()
                .map(|content| String::from_utf8_lossy(&content.bytes).into_owned());
            let _ = explorer.update(cx, |explorer, cx| {
                if let Some(tree) = &mut explorer.tree {
                    tree.ignores.set(&folder, text.as_deref());
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// A press: Ctrl adds the row to the selection or takes it away, Shift selects from the
    /// anchor; a plain press selects the row. It opens on the click, when the button comes up
    /// over it again, as VS Code's list (`onMouseClick`): a row dragged away opens nothing.
    fn click(
        &mut self,
        row: &Row,
        modifiers: Modifiers,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.editing(row) {
            return;
        }
        window.focus(&self.focus, cx);
        if modifiers.control {
            self.selection.toggle(&row.path);
        } else if modifiers.shift {
            self.selection.select_range(&self.paths(), &row.path);
        } else {
            self.selection.set(&row.path);
        }
        cx.notify();
    }

    /// Opens a file in the editor, or opens or closes a folder.
    fn open(&mut self, row: &Row, focus_editor: bool, cx: &mut Context<Self>) {
        if row.is_folder {
            self.toggle(row, cx);
        } else {
            cx.emit(ExplorerEvent::OpenFile {
                path: row.path.clone(),
                focus_editor,
            });
        }
    }

    /// The paths of the rows, in order.
    fn paths(&self) -> Vec<PathBuf> {
        self.rows().into_iter().map(|row| row.path).collect()
    }

    /// Forgets the selection of rows that are gone. The item to reveal stays: its folders may
    /// not be listed yet.
    fn forget_rows_gone(&mut self) {
        let mut paths = self.paths();
        paths.extend(self.pending_reveal.clone());
        self.selection.retain(&paths);
    }

    /// Scrolls to the open file once its row is there.
    fn reveal_pending(&mut self) {
        let Some(path) = &self.pending_reveal else {
            return;
        };
        if let Some(index) = index_of(&self.paths(), path) {
            self.pending_reveal = None;
            self.scroll_to(index, true);
        }
    }

    /// The height of the list: the last frame's.
    fn view_height(&self) -> f32 {
        self.viewport.get()
    }

    /// The furthest the rows can scroll.
    fn max_scroll(&self, rows: usize) -> f32 {
        (rows as f32 * ROW_HEIGHT - self.view_height()).max(0.0)
    }

    fn set_scroll(&mut self, top: f32, rows: usize) {
        self.scroll_top = top.clamp(0.0, self.max_scroll(rows));
    }

    /// Scrolls so that the row shows: to the middle (`reveal(item, 0.5)`), or just enough.
    fn scroll_to(&mut self, index: usize, middle: bool) {
        let rows = self.paths().len();
        let top = index as f32 * ROW_HEIGHT;
        let view = self.view_height();
        let scroll = self.scroll_top.min(self.max_scroll(rows));
        if top >= scroll && top + ROW_HEIGHT <= scroll + view {
            return;
        }
        let wanted = if middle {
            top - (view - ROW_HEIGHT) / 2.0
        } else if top < scroll {
            top
        } else {
            top + ROW_HEIGHT - view
        };
        self.set_scroll(wanted, rows);
    }

    fn scroll_wheel(&mut self, event: &ScrollEvent, cx: &mut Context<Self>) {
        let delta = event.delta.pixel_delta(px(ROW_HEIGHT)).y.as_f32();
        let rows = self.paths().len();
        self.set_scroll(self.scroll_top.min(self.max_scroll(rows)) - delta, rows);
        cx.stop_propagation();
        cx.notify();
    }

    /// The keyboard moved to the row at `index`: it shows, and a single selection follows.
    fn focus_row(&mut self, index: usize, extend: bool) {
        let paths = self.paths();
        let Some(path) = paths.get(index) else { return };
        if extend {
            self.selection.select_range(&paths, path);
        } else {
            self.selection.move_focus(path);
        }
        self.scroll_to(index, false);
    }

    /// The rows a page holds.
    fn page(&self) -> usize {
        ((self.view_height() / ROW_HEIGHT).floor() as usize).max(1)
    }

    /// The commands of VS Code's lists and of its explorer that work on rows. Returns false for
    /// other commands.
    pub fn run(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !EXPLORER_COMMANDS.contains(&id) {
            return false;
        }
        // The text box has the keyboard after these.
        match id {
            "explorer.newFile" => {
                return self.run_edit(|e, w, cx| e.start_new(false, w, cx), window, cx);
            }
            "explorer.newFolder" => {
                return self.run_edit(|e, w, cx| e.start_new(true, w, cx), window, cx);
            }
            "renameFile" => return self.run_edit(Self::start_rename, window, cx),
            "moveFileToTrash" => {
                self.delete(true, window, cx);
                return true;
            }
            "deleteFile" => {
                self.delete(false, window, cx);
                return true;
            }
            "filesExplorer.cut" | "filesExplorer.copy" => {
                self.copy(id == "filesExplorer.cut", cx);
                return true;
            }
            "filesExplorer.paste" => {
                self.paste(window, cx);
                return true;
            }
            "filesExplorer.cancelCut" => {
                self.cancel_cut(cx);
                return true;
            }
            "revealFileInOS" => {
                self.reveal_in_os(cx);
                return true;
            }
            "undo" | "redo" => return self.undo_redo(id == "redo", window, cx),
            "list.find" => {
                self.open_find(window, cx);
                return true;
            }
            "list.closeFind" => {
                self.close_find(window, cx);
                return true;
            }
            "copyFilePath" | "copyRelativeFilePath" => {
                self.copy_paths(id == "copyRelativeFilePath", cx);
                return true;
            }
            _ => {}
        }
        let rows = self.rows();
        let focused = self
            .selection
            .focused()
            .and_then(|path| rows.iter().position(|row| row.path == path));
        let last = rows.len().saturating_sub(1);
        let down = |by: usize| focused.map_or(0, |index| (index + by).min(last));
        let up = |by: usize| focused.map_or(last, |index| index.saturating_sub(by));
        match id {
            "list.focusDown" | "list.focusAnyDown" => self.focus_row(down(1), false),
            "list.focusUp" | "list.focusAnyUp" => self.focus_row(up(1), false),
            "list.focusPageDown" => self.focus_row(down(self.page() - 1).max(down(1)), false),
            "list.focusPageUp" => self.focus_row(up(self.page() - 1).min(up(1)), false),
            "list.focusFirst" | "list.focusAnyFirst" => self.focus_row(0, false),
            "list.focusLast" | "list.focusAnyLast" => self.focus_row(last, false),
            "list.expandSelectionDown" => self.focus_row(down(1), true),
            "list.expandSelectionUp" => self.focus_row(up(1), true),
            "list.selectAll" => self.selection.select_all(&self.paths()),
            "list.clear" => self.selection.clear(),
            "list.toggleSelection" => {
                if let Some(index) = focused {
                    self.selection.toggle(&rows[index].path);
                }
            }
            "list.collapseAll" | "workbench.files.action.collapseExplorerFolders" => {
                self.collapse_all(cx)
            }
            "workbench.files.action.refreshFilesExplorer" => self.refresh(cx),
            "list.collapse" => {
                let Some(index) = focused else { return true };
                let row = &rows[index];
                if row.expandable && row.expanded {
                    self.toggle(row, cx);
                } else if let Some(parent) = rows[..index].iter().rposition(|r| r.depth < row.depth)
                {
                    self.focus_row(parent, false);
                }
            }
            "list.expand" => {
                let Some(index) = focused else { return true };
                let row = &rows[index];
                if row.expandable && !row.expanded {
                    self.toggle(row, cx);
                } else if rows
                    .get(index + 1)
                    .is_some_and(|next| next.depth > row.depth)
                {
                    self.focus_row(index + 1, false);
                }
            }
            // Enter on a folder, and Space: opens or closes it.
            "list.select" | "list.toggleExpand" => {
                let Some(index) = focused else { return true };
                let row = rows[index].clone();
                self.selection.set(&row.path);
                if row.expandable {
                    self.toggle(&row, cx);
                } else if id == "list.select" {
                    self.open(&row, true, cx);
                }
            }
            "explorer.openAndPassFocus" | "filesExplorer.openFilePreserveFocus" => {
                let Some(index) = focused else { return true };
                let row = rows[index].clone();
                if !row.is_folder {
                    self.selection.set(&row.path);
                    self.open(&row, id == "explorer.openAndPassFocus", cx);
                }
            }
            _ => return false,
        }
        window.focus(&self.focus, cx);
        cx.notify();
        true
    }

    /// Starts typing a name, after the one being typed is given up.
    fn run_edit(
        &mut self,
        start: impl FnOnce(&mut Self, &mut Window, &mut Context<Self>),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        self.edit = None;
        start(self, window, cx);
        true
    }

    /// `workbench.files.action.collapseExplorerFolders`
    pub fn collapse_all(&mut self, cx: &mut Context<Self>) {
        if let Some(tree) = &mut self.tree {
            tree.collapse_all();
        }
        self.forget_rows_gone();
        cx.notify();
    }

    /// `workbench.files.action.refreshFilesExplorer`: lists every listed folder again.
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        let Some(tree) = &self.tree else { return };
        let root = tree.root().to_owned();
        let change = FileChange {
            path: root,
            kind: ChangeKind::Updated,
        };
        self.list_changed(&[change], cx);
        if self.options.git_ignore
            && let Some(tree) = &self.tree
        {
            for folder in self.listed_folders(tree) {
                self.read_git_ignore(folder, cx);
            }
        }
    }

    /// What is true of the explorer for key bindings' `when`.
    fn key_context(&self) -> KeyContext {
        let mut context = KeyContext::default();
        context.add("listFocus");
        context.add("filesExplorerFocus");
        context.add("explorerViewletFocus");
        context.add("foldersViewVisible");
        context.add("listSupportsMultiselect");
        context.add("listSupportsFind");
        if self.find.is_some() {
            context.add("treeFindOpen");
        }
        let rows = self.rows();
        let focused = self
            .selection
            .focused()
            .and_then(|path| rows.iter().position(|row| row.path == path));
        if focused.is_some() || !self.selection.selected().is_empty() {
            context.add("listHasSelectionOrFocus");
        }
        if self
            .clipboard
            .as_ref()
            .is_some_and(|clipboard| clipboard.cut)
        {
            context.add("explorerResourceCut");
        }
        if self.clipboard.is_some() {
            context.add("fileCopied");
        }
        if let Some(index) = focused {
            let row = &rows[index];
            context.add("explorerResourceMoveableToTrash");
            if row.is_folder {
                context.add("explorerResourceIsFolder");
            }
            if row.expandable && row.expanded {
                context.add("treeElementCanCollapse");
            }
            if row.expandable && !row.expanded {
                context.add("treeElementCanExpand");
            }
            if row.depth > 1 {
                context.add("treeElementHasParent");
            }
            if rows
                .get(index + 1)
                .is_some_and(|next| next.depth > row.depth)
            {
                context.add("treeElementHasChild");
            }
        }
        context
    }

    /// Opens a folder, as one held over while rows are dragged.
    fn open_folder(&mut self, folder: &Path, cx: &mut Context<Self>) {
        let Some(tree) = &mut self.tree else { return };
        tree.set_expanded(&[folder.to_owned()], true);
        self.list_wanted(cx);
        cx.notify();
    }

    /// Opens or closes a folder, the folders that share its row with it, or the files nested
    /// under a file.
    fn toggle(&mut self, row: &Row, cx: &mut Context<Self>) {
        let Some(tree) = &mut self.tree else { return };
        if row.is_folder {
            let folders: Vec<PathBuf> = row.chain.iter().map(|(path, _)| path.clone()).collect();
            tree.set_expanded(&folders, !row.expanded);
        } else if row.expandable {
            tree.toggle_nest(&row.path);
        }
        self.list_wanted(cx);
        cx.notify();
    }
}

fn relative_to(root: &Path, path: &Path) -> Option<PathBuf> {
    backend::relative(root, path)
}

impl Render for Explorer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = active_theme::colors(cx);
        let icons = file_icons::active(cx);
        let focused = self.focus.contains_focused(window, cx);
        // `align-icons-and-twisties` and `hide-arrows` of `explorerView.ts`.
        let file_twistie = !(icons.has_file_icons() && !icons.has_folder_icons());
        let arrows = !icons.hides_explorer_arrows();
        let (selected_bg, selected_fg) = if focused {
            (
                colors.list_active_selection_bg,
                colors.list_active_selection_fg,
            )
        } else {
            (
                colors.list_inactive_selection_bg,
                colors.list_inactive_selection_fg,
            )
        };

        let title = div()
            .flex_none()
            .h(px(TITLE_HEIGHT))
            .pl(px(TITLE_PADDING))
            .flex()
            .items_center()
            .text_size(px(SMALL_FONT))
            .text_color(rgba(colors.side_bar_title_fg))
            .child("EXPLORER");
        let name = match &self.tree {
            Some(tree) => {
                let root = tree.root();
                root.file_name()
                    .map_or_else(|| root.to_string_lossy(), |name| name.to_string_lossy())
                    .into_owned()
            }
            None => "No Folder Opened".to_owned(),
        };
        let action = |name: &'static str, shape: &'static str| {
            div()
                .id(name)
                .debug_selector(move || name.into())
                .flex_none()
                .ml(px(ACTION_GAP))
                .p(px(ACTION_PADDING))
                .rounded(px(ACTION_RADIUS))
                .hover(move |style| style.bg(rgba(colors.toolbar_hover)))
                .child(
                    svg()
                        .data(shape.as_bytes())
                        .size(px(ICON_SIZE))
                        .text_color(rgba(colors.side_bar_section_fg)),
                )
        };
        let actions = self.tree.is_some().then(|| {
            div()
                .ml_auto()
                .mr(px(ACTIONS_RIGHT))
                .flex()
                .items_center()
                .invisible()
                .group_hover(EXPLORER_GROUP, |style| style.visible())
                .when(focused, |actions| actions.visible())
                .child(
                    action("explorer-new-file", icons::FILE_PLUS).on_click(cx.listener(
                        |explorer, _, window, cx| {
                            explorer.run("explorer.newFile", window, cx);
                        },
                    )),
                )
                .child(
                    action("explorer-new-folder", icons::FOLDER_PLUS).on_click(cx.listener(
                        |explorer, _, window, cx| {
                            explorer.run("explorer.newFolder", window, cx);
                        },
                    )),
                )
                .child(
                    action("explorer-refresh", icons::REFRESH)
                        .on_click(cx.listener(|explorer, _, _, cx| explorer.refresh(cx))),
                )
                .child(
                    action("explorer-collapse", icons::COLLAPSE_ALL)
                        .on_click(cx.listener(|explorer, _, _, cx| explorer.collapse_all(cx))),
                )
        });
        let header = div()
            .debug_selector(|| "explorer-header".into())
            .flex_none()
            .h(px(HEADER_HEIGHT))
            .pl(px(TWISTIE_WIDTH + 4.0))
            .flex()
            .items_center()
            .bg(rgba(colors.side_bar_section_bg))
            .when(colors.side_bar_section_border & 0xff != 0, |header| {
                header
                    .border_t_1()
                    .border_color(rgba(colors.side_bar_section_border))
            })
            .text_size(px(SMALL_FONT))
            .font_weight(gpui::FontWeight::BOLD)
            .text_color(rgba(colors.side_bar_section_fg))
            .child(SharedString::from(name.to_uppercase()))
            .children(actions);
        let open_editors = self.render_open_editors(window, cx);
        let welcome = self.tree.is_none().then(|| {
            let button = div()
                .id("explorer-open-folder")
                .debug_selector(|| "explorer-open-folder".into())
                .w_full()
                .max_w(px(BUTTON_MAX_WIDTH))
                .h(px(BUTTON_HEIGHT))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(BUTTON_RADIUS))
                .bg(rgba(colors.button_bg))
                .text_color(rgba(colors.button_fg))
                .hover(move |style| style.bg(rgba(colors.button_hover_bg)))
                .cursor_pointer()
                .child("Open Folder")
                .on_click(cx.listener(|_, _, _, cx| cx.emit(ExplorerEvent::OpenFolder)));
            div()
                .px(px(WELCOME_PADDING))
                .flex()
                .flex_col()
                .items_center()
                .text_size(px(FONT_SIZE))
                .child(
                    div()
                        .w_full()
                        .mt(px(WELCOME_GAP))
                        .child("You have not yet opened a folder."),
                )
                .child(
                    div()
                        .w_full()
                        .mt(px(WELCOME_GAP))
                        .flex()
                        .justify_center()
                        .child(button),
                )
        });

        let all = self.rows();
        let count = all.len();
        let view = self.view_height();
        // Before the first frame the list's height is not known: the window's is enough.
        let shown = if view > 0.0 {
            view
        } else {
            window.viewport_size().height.as_f32()
        };
        let top = self.scroll_top.min(self.max_scroll(count)).max(0.0);
        let first = (top / ROW_HEIGHT).floor() as usize;
        let last = (((top + shown) / ROW_HEIGHT).ceil() as usize).min(count);
        let focused_path = self.selection.focused().map(Path::to_owned);
        let find_box = self.render_find(cx);
        let selection_drag = self
            .options
            .drag_and_drop
            .then(|| self.dragged_selection(&all));
        let root_is_drop_target = self
            .tree
            .as_ref()
            .is_some_and(|tree| self.in_drop_target(tree.root(), cx));
        let rows = all.into_iter().take(last).skip(first).map(|row| {
            let editing = self.edit.as_ref().filter(|_| self.editing(&row));
            let selected = self.selection.is_selected(&row.path) && editing.is_none();
            let has_focus_outline =
                focused && editing.is_none() && focused_path.as_deref() == Some(row.path.as_path());
            let kind = if row.is_folder {
                ItemKind::Folder
            } else {
                ItemKind::File
            };
            let language = (!row.is_folder).then(|| file_icons::language_id(&row.path, None));
            let has_chevron = row.expandable;
            let item = file_icons::describe(&row.path, kind, row.expanded, language);
            let icon = file_icons::icon(&item, window, cx);
            let has_twistie = arrows && (row.is_folder || file_twistie);
            let toggled = row.clone();
            let twistie = has_twistie.then(|| {
                let chevron = has_chevron.then(|| {
                    let shape = if row.expanded {
                        CHEVRON_DOWN
                    } else {
                        CHEVRON_RIGHT
                    };
                    let debug_name: SharedString =
                        format!("explorer-chevron-{}", row.name()).into();
                    svg()
                        .debug_selector(move || debug_name.to_string())
                        .relative()
                        .left(px(TWISTIE_SHIFT))
                        .data(shape.as_bytes())
                        .size(px(ICON_SIZE))
                        .text_color(rgba(colors.side_bar_fg))
                });
                div()
                    .flex_none()
                    .w(px(TWISTIE_WIDTH))
                    .mr(px(TWISTIE_GAP))
                    .flex()
                    .items_center()
                    .justify_center()
                    .children(chevron)
                    .when(!row.is_folder && row.expandable, |twistie| {
                        // A click on a nested file's twistie shows or hides its nests; one on
                        // its name opens it.
                        twistie.on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |explorer, _, window, cx| {
                                cx.stop_propagation();
                                window.focus(&explorer.focus, cx);
                                explorer.toggle(&toggled, cx);
                            }),
                        )
                    })
            });
            let id = SharedString::from(row.path.to_string_lossy().into_owned());
            let name = row.label();
            let indent = INDENT * row.depth as f32;
            let debug_name: SharedString = format!("explorer-row-{name}").into();
            // `.explorer-item.cut`
            let cut = self.is_cut(&row.path);
            let menu_path = row.path.clone();
            let drop_target = self.in_drop_target(&row.path, cx);
            let drag = selection_drag
                .as_ref()
                .filter(|_| editing.is_none())
                .map(|selection| {
                    if self.selection.is_selected(&row.path) {
                        selection.clone()
                    } else {
                        dnd::DraggedItems::new(vec![operations::Item {
                            path: row.path.clone(),
                            is_folder: row.is_folder,
                        }])
                    }
                });
            // `list.focusOutline` is drawn inside the row, as VS Code's `outline-offset: -1px`.
            let outline = has_focus_outline.then(|| {
                div()
                    .absolute()
                    .inset_0()
                    .border_1()
                    .border_color(rgba(colors.list_focus_outline))
            });
            div()
                .id(gpui::ElementId::Name(id))
                .debug_selector(move || debug_name.to_string())
                .relative()
                .flex_none()
                .h(px(ROW_HEIGHT))
                .pl(px(indent))
                .flex()
                .flex_row()
                .items_center()
                .text_size(px(FONT_SIZE))
                .when(cut, |row| row.opacity(0.5))
                .when(selected, |row| {
                    row.bg(rgba(selected_bg))
                        .when(selected_fg & 0xff != 0, |row| {
                            row.text_color(rgba(selected_fg))
                        })
                })
                .when(!selected, |row| {
                    row.hover(move |style| style.bg(rgba(colors.list_hover_bg)))
                })
                // `.monaco-list-row.drop-target`, over the selection.
                .when(drop_target, |row| row.bg(rgba(colors.list_drop_bg)))
                .when_some(drag, |row, drag| {
                    row.on_drag(drag, |drag, _, _, cx| cx.new(|_| drag.clone()))
                })
                .children(twistie)
                .children(icon.map(|icon| div().flex_none().mr(px(ICON_GAP)).child(icon)))
                .map(|line| match editing {
                    Some(edit) => line.child(name_box(edit, &colors)),
                    None => {
                        let highlight = self.highlight(&name).map(|range| {
                            let style = gpui::HighlightStyle {
                                color: Some(rgba(colors.list_highlight_fg).into()),
                                ..Default::default()
                            };
                            (range, style)
                        });
                        let text = gpui::StyledText::new(name).with_highlights(highlight);
                        line.child(div().whitespace_nowrap().child(text))
                    }
                })
                .children(outline)
                .when(editing.is_some(), |line| {
                    // Enter and Escape are the box's, as VS Code's `InputBox` key handlers. Enter
                    // comes as the command that types a line break.
                    line.capture_action(cx.listener(
                        |explorer, command: &RunCommand, window, cx| {
                            if text_field::is_line_break(command) {
                                explorer.accept_edit(window, cx);
                                cx.stop_propagation();
                            }
                        },
                    ))
                    .capture_key_down(cx.listener(
                        |explorer, event: &gpui::KeyDownEvent, window, cx| {
                            if event.keystroke.key == "escape" {
                                explorer.cancel_edit(window, cx);
                                cx.stop_propagation();
                            }
                        },
                    ))
                })
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |explorer, event: &gpui::MouseDownEvent, window, cx| {
                        cx.stop_propagation();
                        explorer.open_menu(Some(menu_path.clone()), event.position, window, cx);
                    }),
                )
                .on_mouse_down(MouseButton::Left, {
                    let row = row.clone();
                    cx.listener(move |explorer, event: &gpui::MouseDownEvent, window, cx| {
                        explorer.click(&row, event.modifiers, window, cx);
                    })
                })
                .on_click(
                    cx.listener(move |explorer, event: &gpui::ClickEvent, _, cx| {
                        let modifiers = event.modifiers();
                        let plain = !modifiers.control && !modifiers.shift;
                        if plain && !explorer.editing(&row) {
                            explorer.open(&row, false, cx);
                        }
                    }),
                )
        });

        let scrollbar = Scrollbar::new(
            shown as f64,
            count as f64 * ROW_HEIGHT as f64,
            top as f64,
            0.0,
        );
        let slider = scrollbar.map(|bar| {
            let dragging = self.drag.is_some();
            let color = if dragging {
                colors.scrollbar_slider_active
            } else {
                colors.scrollbar_slider
            };
            div()
                .id("explorer-scrollbar")
                .debug_selector(|| "explorer-scrollbar".into())
                .absolute()
                .top_0()
                .right_0()
                .w(px(SCROLLBAR_WIDTH))
                .h_full()
                .invisible()
                .group_hover(LIST_GROUP, |style| style.visible())
                .when(dragging, |track| track.visible())
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |explorer, event: &gpui::MouseDownEvent, _, cx| {
                        cx.stop_propagation();
                        let offset = (event.position.y - explorer.list_top.get()).as_f32();
                        let slider_top = bar.slider_position() as f32;
                        let on_slider =
                            offset >= slider_top && offset < slider_top + bar.slider_size() as f32;
                        let rows = explorer.paths().len();
                        if !on_slider {
                            explorer.set_scroll(bar.position_for_click(offset as f64) as f32, rows);
                        }
                        explorer.drag = Some((event.position.y.as_f32(), explorer.scroll_top, bar));
                        cx.notify();
                    }),
                )
                .child(
                    div()
                        .absolute()
                        .left_0()
                        .w_full()
                        .top(px(bar.slider_position() as f32))
                        .h(px(bar.slider_size() as f32))
                        .bg(rgba(color))
                        .hover(move |style| style.bg(rgba(colors.scrollbar_slider_hover))),
                )
        });
        let viewport = self.viewport.clone();
        let list_top = self.list_top.clone();
        let list = self.tree.is_some().then(|| {
            div()
                .debug_selector(|| "explorer-list".into())
                .group(LIST_GROUP)
                .relative()
                .flex_1()
                .overflow_hidden()
                .child(
                    canvas(
                        move |bounds, _, _| {
                            viewport.set(bounds.size.height.as_f32());
                            list_top.set(bounds.origin.y);
                        },
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .size_full(),
                )
                .child(
                    div()
                        .absolute()
                        .left_0()
                        .right_0()
                        .top(px(first as f32 * ROW_HEIGHT - top))
                        .flex()
                        .flex_col()
                        .children(rows),
                )
                .children(slider)
                .children(find_box)
                .when(root_is_drop_target, |list| {
                    list.bg(rgba(colors.list_drop_bg))
                })
                .on_drag_move(cx.listener(
                    |explorer, event: &gpui::DragMoveEvent<dnd::DraggedItems>, window, cx| {
                        explorer.drag_moved(event, window, cx);
                    },
                ))
                .on_drop(
                    cx.listener(|explorer, dragged: &dnd::DraggedItems, window, cx| {
                        let y = window.mouse_position().y.as_f32();
                        explorer.dropped(dragged, y, window, cx);
                    }),
                )
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(|explorer, event: &gpui::MouseDownEvent, window, cx| {
                        explorer.open_menu(None, event.position, window, cx);
                    }),
                )
                .on_scroll(cx.listener(|explorer, event, _, cx| {
                    explorer.scroll_wheel(event, cx);
                }))
        });

        div()
            .debug_selector(|| "explorer".into())
            .key_context(self.key_context())
            .on_action(cx.listener(|explorer, command: &RunCommand, window, cx| {
                if !explorer.run(&command.id, window, cx) {
                    cx.propagate();
                }
            }))
            .track_focus(&self.focus)
            .on_key_down(
                cx.listener(|explorer, event: &gpui::KeyDownEvent, window, cx| {
                    if explorer.focus.is_focused(window) && explorer.type_navigate(event, cx) {
                        cx.stop_propagation();
                    }
                }),
            )
            .group(EXPLORER_GROUP)
            .size_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .text_color(rgba(colors.side_bar_fg))
            .on_mouse_move(
                cx.listener(|explorer, event: &gpui::MouseMoveEvent, _, cx| {
                    let Some((from, scroll, bar)) = explorer.drag else {
                        return;
                    };
                    if event.pressed_button != Some(MouseButton::Left) {
                        explorer.drag = None;
                        cx.notify();
                        return;
                    }
                    let moved = event.position.y.as_f32() - from;
                    let rows = explorer.paths().len();
                    explorer.set_scroll(scroll + bar.distance_for_drag(moved as f64) as f32, rows);
                    cx.notify();
                }),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|explorer, _, _, cx| {
                    if explorer.drag.take().is_some() {
                        cx.notify();
                    }
                }),
            )
            .child(title)
            .children(open_editors)
            .child(header)
            .children(welcome)
            .children(list)
    }
}

/// The text box in a row, with what is wrong with the name under it.
fn name_box(edit: &edit::NameEdit, colors: &crate::colors::Colors) -> impl IntoElement {
    let message = edit.message.as_ref().map(|message| {
        div()
            .absolute()
            .top(px(ROW_HEIGHT))
            .left_0()
            .right_0()
            .child(edit::message_box(message, colors))
    });
    div()
        .debug_selector(|| "explorer-name-box".into())
        .relative()
        .flex_1()
        .min_w(px(0.0))
        .h_full()
        .flex()
        .bg(rgba(colors.input_bg))
        .text_color(rgba(colors.input_fg))
        .border_1()
        .border_color(rgba(colors.focus_border))
        .child(edit.field.clone())
        .children(message)
}

#[cfg(test)]
pub(crate) mod tests {
    use std::fs;

    use gpui::{Bounds, Entity, Modifiers, Pixels, TestAppContext, VisualTestContext, size};

    use super::*;

    /// A folder with a file in it, a subfolder, and the explorer showing it with the file open.
    pub(crate) fn explorer(
        cx: &mut TestAppContext,
    ) -> (tempfile::TempDir, Entity<Explorer>, &mut VisualTestContext) {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("src")).unwrap();
        fs::write(dir.path().join("src").join("lib.rs"), "").unwrap();
        fs::write(dir.path().join("README.md"), "").unwrap();
        let file = dir.path().join("README.md");
        let root = dir.path().to_owned();
        cx.update(crate::keymap::install);
        let (explorer, cx) = cx.add_window_view(|_, cx| {
            let mut explorer = Explorer::new(Arc::new(backend::LocalBackend), cx);
            explorer.set_root(Some(root), &[], 0.0, cx);
            explorer.show_file(Some(&file), cx);
            explorer
        });
        cx.simulate_resize(size(px(300.0), px(400.0)));
        cx.run_until_parked();
        (dir, explorer, cx)
    }

    /// A folder of 100 files, `f000.txt` to `f099.txt`, scrolled `scroll_top` down.
    fn long(
        cx: &mut TestAppContext,
        scroll_top: f32,
    ) -> (tempfile::TempDir, Entity<Explorer>, &mut VisualTestContext) {
        let dir = tempfile::tempdir().unwrap();
        for i in 0..100 {
            fs::write(dir.path().join(format!("f{i:03}.txt")), "").unwrap();
        }
        let root = dir.path().to_owned();
        cx.update(crate::keymap::install);
        let (explorer, cx) = cx.add_window_view(|_, cx| {
            let mut explorer = Explorer::new(Arc::new(backend::LocalBackend), cx);
            explorer.set_root(Some(root), &[], scroll_top, cx);
            explorer
        });
        cx.simulate_resize(size(px(300.0), px(400.0)));
        cx.run_until_parked();
        (dir, explorer, cx)
    }

    pub(crate) fn focus(explorer: &Entity<Explorer>, cx: &mut VisualTestContext) {
        cx.update(|window, cx| {
            let handle = explorer.read(cx).focus.clone();
            window.focus(&handle, cx);
        });
        cx.run_until_parked();
    }

    pub(crate) fn keys(cx: &mut VisualTestContext, keys: &str) {
        cx.simulate_keystrokes(keys);
        cx.run_until_parked();
    }

    pub(crate) fn selected(explorer: &Entity<Explorer>, cx: &VisualTestContext) -> Vec<String> {
        explorer.read_with(cx, |explorer, _| {
            let names = explorer.selected().iter();
            names
                .map(|path| path.file_name().unwrap().to_string_lossy().into_owned())
                .collect()
        })
    }

    /// The events the explorer sends.
    fn events(
        explorer: &Entity<Explorer>,
        cx: &mut VisualTestContext,
    ) -> std::rc::Rc<std::cell::RefCell<Vec<(PathBuf, bool)>>> {
        let opened = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let seen = opened.clone();
        cx.update(|_, cx| {
            cx.subscribe(explorer, move |_, event: &ExplorerEvent, _| {
                if let ExplorerEvent::OpenFile { path, focus_editor } = event {
                    seen.borrow_mut().push((path.clone(), *focus_editor));
                }
            })
            .detach();
        });
        opened
    }

    #[gpui::test]
    fn the_keyboard_moves_through_the_rows_and_opens_and_closes_folders(cx: &mut TestAppContext) {
        let (_dir, explorer, cx) = explorer(cx);
        focus(&explorer, cx);
        // The open file is selected; the selection follows the keyboard.
        assert_eq!(selected(&explorer, cx), ["README.md"]);
        keys(cx, "up");
        assert_eq!(selected(&explorer, cx), ["src"]);
        keys(cx, "right");
        assert!(bounds(cx, "explorer-row-lib.rs").is_some());
        keys(cx, "right");
        assert_eq!(selected(&explorer, cx), ["lib.rs"]);
        keys(cx, "left");
        assert_eq!(selected(&explorer, cx), ["src"]);
        keys(cx, "left");
        assert!(bounds(cx, "explorer-row-lib.rs").is_none());
        keys(cx, "enter");
        assert!(bounds(cx, "explorer-row-lib.rs").is_some());
        keys(cx, "space");
        assert!(bounds(cx, "explorer-row-lib.rs").is_none());
        keys(cx, "end");
        assert_eq!(selected(&explorer, cx), ["README.md"]);
        keys(cx, "home");
        assert_eq!(selected(&explorer, cx), ["src"]);
    }

    #[gpui::test]
    fn enter_opens_a_file_in_the_editor_and_space_keeps_the_keyboard(cx: &mut TestAppContext) {
        let (dir, explorer, cx) = explorer(cx);
        let opened = events(&explorer, cx);
        focus(&explorer, cx);
        let readme = dir.path().join("README.md");
        keys(cx, "space");
        keys(cx, "enter");
        assert_eq!(*opened.borrow(), [(readme.clone(), false), (readme, true)]);
        // A click opens, and leaves the keyboard in the explorer.
        let file = bounds(cx, "explorer-row-README.md").unwrap();
        cx.simulate_click(file.center(), Modifiers::none());
        assert!(!opened.borrow().last().unwrap().1);
    }

    #[gpui::test]
    fn ctrl_and_shift_select_several_rows(cx: &mut TestAppContext) {
        let (_dir, explorer, cx) = explorer(cx);
        let opened = events(&explorer, cx);
        let src = bounds(cx, "explorer-row-src").unwrap();
        let readme = bounds(cx, "explorer-row-README.md").unwrap();
        cx.simulate_click(src.center(), Modifiers::none());
        cx.run_until_parked();
        assert_eq!(selected(&explorer, cx), ["src"]);
        // `src` opened; README.md is now the third row.
        let readme = bounds(cx, "explorer-row-README.md").unwrap_or(readme);
        cx.simulate_click(readme.center(), Modifiers::control());
        cx.run_until_parked();
        assert_eq!(selected(&explorer, cx), ["src", "README.md"]);
        // Neither opened a file.
        assert!(opened.borrow().is_empty());
        cx.simulate_click(src.center(), Modifiers::control());
        cx.run_until_parked();
        assert_eq!(selected(&explorer, cx), ["README.md"]);
        // Ctrl+click moved the anchor to `src`.
        cx.simulate_click(readme.center(), Modifiers::shift());
        cx.run_until_parked();
        assert_eq!(selected(&explorer, cx), ["src", "lib.rs", "README.md"]);
        keys(cx, "escape");
        assert!(selected(&explorer, cx).is_empty());
        keys(cx, "ctrl-a");
        assert_eq!(selected(&explorer, cx), ["src", "lib.rs", "README.md"]);
        // A click closes `src` again.
        cx.simulate_click(src.center(), Modifiers::none());
        cx.run_until_parked();
        keys(cx, "shift-down");
        assert_eq!(selected(&explorer, cx), ["src", "README.md"]);
    }

    #[gpui::test]
    fn only_the_rows_in_view_are_drawn_and_the_wheel_scrolls(cx: &mut TestAppContext) {
        let (_dir, explorer, cx) = long(cx, 0.0);
        assert!(bounds(cx, "explorer-row-f000.txt").is_some());
        assert!(bounds(cx, "explorer-row-f050.txt").is_none());
        let list = bounds(cx, "explorer-list").unwrap();
        cx.simulate_event(gpui::ScrollEvent {
            position: list.center(),
            delta: gpui::ScrollDelta::Pixels(gpui::point(px(0.0), px(-50.0 * ROW_HEIGHT))),
            ..Default::default()
        });
        cx.run_until_parked();
        assert_eq!(
            explorer.read_with(cx, |e, _| e.scroll_top()),
            50.0 * ROW_HEIGHT
        );
        let row = bounds(cx, "explorer-row-f050.txt").unwrap();
        assert_eq!(row.origin.y, list.origin.y);
        assert!(bounds(cx, "explorer-row-f000.txt").is_none());
        // No further than the last row.
        cx.simulate_event(gpui::ScrollEvent {
            position: list.center(),
            delta: gpui::ScrollDelta::Pixels(gpui::point(px(0.0), px(-100.0 * ROW_HEIGHT))),
            ..Default::default()
        });
        cx.run_until_parked();
        let last = bounds(cx, "explorer-row-f099.txt").unwrap();
        assert_eq!(last.bottom(), list.bottom());
    }

    #[gpui::test]
    fn the_scrollbar_shows_over_the_list_and_a_click_on_it_scrolls(cx: &mut TestAppContext) {
        let (_dir, explorer, cx) = long(cx, 0.0);
        let list = bounds(cx, "explorer-list").unwrap();
        cx.simulate_mouse_move(list.center(), None, Modifiers::none());
        cx.run_until_parked();
        let bar = bounds(cx, "explorer-scrollbar").unwrap();
        assert_eq!(bar.size.width, px(SCROLLBAR_WIDTH));
        assert_eq!(bar.right(), list.right());
        // Near the end of the track: the slider's middle goes there.
        let near_end = gpui::point(bar.center().x, bar.bottom() - px(5.0));
        cx.simulate_click(near_end, Modifiers::none());
        cx.run_until_parked();
        let rows = 100.0 * ROW_HEIGHT;
        let most = rows - list.size.height.as_f32();
        let top = explorer.read_with(cx, |e, _| e.scroll_top());
        assert!(top > most * 0.9, "{top} of {most}");
    }

    #[gpui::test]
    fn the_scroll_is_restored_and_the_open_file_is_scrolled_to(cx: &mut TestAppContext) {
        let (dir, explorer, cx) = long(cx, 2.0 * ROW_HEIGHT);
        let list = bounds(cx, "explorer-row-f002.txt").unwrap();
        assert_eq!(list.origin.y, px(TITLE_HEIGHT + HEADER_HEIGHT));
        let file = dir.path().join("f080.txt");
        explorer.update(cx, |explorer, cx| explorer.show_file(Some(&file), cx));
        cx.run_until_parked();
        // To the middle of the list.
        let row = bounds(cx, "explorer-row-f080.txt").unwrap();
        let list = bounds(cx, "explorer-list").unwrap();
        assert!((row.center().y - list.center().y).abs() <= px(ROW_HEIGHT));
        // The keyboard scrolls just enough.
        focus(&explorer, cx);
        let before = explorer.read_with(cx, |e, _| e.scroll_top());
        keys(cx, "end");
        let last = bounds(cx, "explorer-row-f099.txt").unwrap();
        assert_eq!(last.bottom(), list.bottom());
        assert!(explorer.read_with(cx, |e, _| e.scroll_top()) > before);
    }

    pub(crate) fn click_on(cx: &mut VisualTestContext, name: &'static str) {
        let at = bounds(cx, name).unwrap_or_else(|| panic!("no {name}"));
        cx.simulate_click(at.center(), Modifiers::none());
        cx.run_until_parked();
    }

    fn message(cx: &mut VisualTestContext) -> bool {
        bounds(cx, "explorer-name-message").is_some()
    }

    #[gpui::test]
    fn new_file_makes_the_file_where_the_focus_is_and_opens_it(cx: &mut TestAppContext) {
        let (dir, explorer, cx) = explorer(cx);
        let opened = events(&explorer, cx);
        focus(&explorer, cx);
        // The focus is on README.md, in the root: the box is the first row.
        click_on(cx, "explorer-new-file");
        let row = bounds(cx, "explorer-name-box").unwrap();
        assert_eq!(row.origin.y, px(TITLE_HEIGHT + HEADER_HEIGHT));
        cx.simulate_input("notes.txt");
        keys(cx, "enter");
        let file = dir.path().join("notes.txt");
        assert!(file.is_file());
        assert!(bounds(cx, "explorer-name-box").is_none());
        assert!(bounds(cx, "explorer-row-notes.txt").is_some());
        assert_eq!(selected(&explorer, cx), ["notes.txt"]);
        assert_eq!(*opened.borrow(), [(file, true)]);
    }

    #[gpui::test]
    fn new_folder_in_a_folder_makes_the_folders_a_name_has(cx: &mut TestAppContext) {
        let (dir, explorer, cx) = explorer(cx);
        click_on(cx, "explorer-row-src");
        click_on(cx, "explorer-new-folder");
        // Under `src`, one level in.
        let src = bounds(cx, "explorer-row-src").unwrap();
        let row = bounds(cx, "explorer-name-box").unwrap();
        assert_eq!(row.origin.y, src.origin.y + px(ROW_HEIGHT));
        cx.simulate_input("a/b");
        keys(cx, "enter");
        assert!(dir.path().join("src/a/b").is_dir());
        // `a` has only `b` in it: they share a row.
        assert!(bounds(cx, "explorer-row-a/b").is_some());
        assert_eq!(selected(&explorer, cx), ["b"]);
    }

    #[gpui::test]
    fn f2_renames_and_selects_the_name_without_its_extension(cx: &mut TestAppContext) {
        let (dir, explorer, cx) = explorer(cx);
        let moved = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let seen = moved.clone();
        cx.update(|_, cx| {
            cx.subscribe(&explorer, move |_, event: &ExplorerEvent, _| {
                if let ExplorerEvent::Moved { from, to } = event {
                    seen.borrow_mut().push((from.clone(), to.clone()));
                }
            })
            .detach();
        });
        focus(&explorer, cx);
        keys(cx, "f2");
        cx.simulate_input("INTRO");
        keys(cx, "enter");
        let to = dir.path().join("INTRO.md");
        assert!(to.is_file());
        assert!(!dir.path().join("README.md").exists());
        assert!(bounds(cx, "explorer-row-INTRO.md").is_some());
        assert_eq!(*moved.borrow(), [(dir.path().join("README.md"), to)]);
    }

    #[gpui::test]
    fn a_wrong_name_is_said_and_not_used_and_escape_gives_up(cx: &mut TestAppContext) {
        let (dir, explorer, cx) = explorer(cx);
        focus(&explorer, cx);
        click_on(cx, "explorer-new-file");
        cx.simulate_input("src");
        cx.run_until_parked();
        assert!(message(cx));
        keys(cx, "enter");
        // Still typing.
        assert!(bounds(cx, "explorer-name-box").is_some());
        cx.simulate_input("x");
        cx.run_until_parked();
        assert!(!message(cx));
        keys(cx, "escape");
        assert!(bounds(cx, "explorer-name-box").is_none());
        assert!(!dir.path().join("srcx").exists());
        // Renaming to the same name changes nothing.
        keys(cx, "f2");
        keys(cx, "enter");
        assert!(dir.path().join("README.md").is_file());
        assert!(!message(cx));
    }

    #[gpui::test]
    fn the_headers_buttons_refresh_and_close_every_folder(cx: &mut TestAppContext) {
        let (dir, explorer, cx) = explorer(cx);
        focus(&explorer, cx);
        let folder = bounds(cx, "explorer-row-src").unwrap();
        cx.simulate_click(folder.center(), Modifiers::none());
        cx.run_until_parked();
        assert!(bounds(cx, "explorer-row-lib.rs").is_some());
        // Nothing is watched in this test: only Refresh shows the new file.
        fs::write(dir.path().join("src/new.rs"), "").unwrap();
        cx.run_until_parked();
        assert!(bounds(cx, "explorer-row-new.rs").is_none());
        let refresh = bounds(cx, "explorer-refresh").unwrap();
        cx.simulate_click(refresh.center(), Modifiers::none());
        cx.run_until_parked();
        assert!(bounds(cx, "explorer-row-new.rs").is_some());
        let collapse = bounds(cx, "explorer-collapse").unwrap();
        cx.simulate_click(collapse.center(), Modifiers::none());
        cx.run_until_parked();
        assert!(bounds(cx, "explorer-row-lib.rs").is_none());
    }

    pub(crate) fn bounds(cx: &mut VisualTestContext, name: &'static str) -> Option<Bounds<Pixels>> {
        cx.debug_bounds(name)
    }

    /// Watches the folder, as the app does.
    pub(crate) fn watch(explorer: &Entity<Explorer>, cx: &mut VisualTestContext) {
        cx.executor().allow_parking();
        explorer.update(cx, |explorer, cx| explorer.watch_in_test(cx));
        // The watcher starts on its own thread.
        std::thread::sleep(std::time::Duration::from_millis(300));
    }

    /// Waits for the watcher until `done`, and says how long that took. Fails after 5 s.
    pub(crate) fn until(
        cx: &mut VisualTestContext,
        mut done: impl FnMut(&mut VisualTestContext) -> bool,
    ) -> std::time::Duration {
        let start = std::time::Instant::now();
        loop {
            cx.run_until_parked();
            if done(cx) {
                return start.elapsed();
            }
            assert!(
                start.elapsed() < std::time::Duration::from_secs(5),
                "timed out"
            );
            // Timers run on the test clock: it goes as fast as the real one here.
            std::thread::sleep(std::time::Duration::from_millis(10));
            cx.executor()
                .advance_clock(std::time::Duration::from_millis(10));
        }
    }

    #[gpui::test]
    fn files_other_programs_make_and_delete_show_within_a_second(cx: &mut TestAppContext) {
        let (dir, explorer, cx) = explorer(cx);
        watch(&explorer, cx);
        fs::write(dir.path().join("new.txt"), "").unwrap();
        let took = until(cx, |cx| bounds(cx, "explorer-row-new.txt").is_some());
        assert!(took < std::time::Duration::from_secs(1), "took {took:?}");
        fs::rename(dir.path().join("new.txt"), dir.path().join("renamed.txt")).unwrap();
        until(cx, |cx| {
            bounds(cx, "explorer-row-renamed.txt").is_some()
                && bounds(cx, "explorer-row-new.txt").is_none()
        });
        fs::remove_file(dir.path().join("renamed.txt")).unwrap();
        until(cx, |cx| bounds(cx, "explorer-row-renamed.txt").is_none());
    }

    #[gpui::test]
    fn a_folder_deleted_by_another_program_goes_with_what_was_open_in_it(cx: &mut TestAppContext) {
        let (dir, explorer, cx) = explorer(cx);
        watch(&explorer, cx);
        let folder = bounds(cx, "explorer-row-src").unwrap();
        cx.simulate_click(folder.center(), Modifiers::none());
        cx.run_until_parked();
        assert!(bounds(cx, "explorer-row-lib.rs").is_some());
        fs::remove_dir_all(dir.path().join("src")).unwrap();
        until(cx, |cx| bounds(cx, "explorer-row-src").is_none());
        assert!(bounds(cx, "explorer-row-lib.rs").is_none());
        // Made again, it is closed.
        fs::create_dir(dir.path().join("src")).unwrap();
        fs::write(dir.path().join("src/lib.rs"), "").unwrap();
        until(cx, |cx| bounds(cx, "explorer-row-src").is_some());
        assert!(bounds(cx, "explorer-row-lib.rs").is_none());
        assert_eq!(
            explorer.read_with(cx, |e, _| e.expanded_relative()),
            Vec::<String>::new()
        );
    }

    #[gpui::test]
    fn a_changed_gitignore_hides_what_it_names(cx: &mut TestAppContext) {
        let (dir, explorer, cx) = explorer(cx);
        let settings = Settings::parse(r#"{ "explorer.excludeGitIgnore": true }"#).unwrap();
        explorer.update(cx, |explorer, cx| explorer.set_settings(&settings, cx));
        cx.run_until_parked();
        watch(&explorer, cx);
        fs::write(
            dir.path().join(".gitignore"),
            "src/
",
        )
        .unwrap();
        until(cx, |cx| bounds(cx, "explorer-row-src").is_none());
        fs::remove_file(dir.path().join(".gitignore")).unwrap();
        until(cx, |cx| bounds(cx, "explorer-row-src").is_some());
    }

    #[gpui::test]
    fn the_folder_is_shown(cx: &mut TestAppContext) {
        let (_dir, _explorer, cx) = explorer(cx);
        let folder = bounds(cx, "explorer-row-src").unwrap();
        let file = bounds(cx, "explorer-row-README.md").unwrap();
        // Below the title and the header, one row each, the folder first.
        assert_eq!(folder.origin.y, px(TITLE_HEIGHT + HEADER_HEIGHT));
        assert_eq!(file.origin.y, folder.origin.y + px(ROW_HEIGHT));
        assert_eq!(folder.size.height, px(ROW_HEIGHT));
        assert!(bounds(cx, "explorer-row-lib.rs").is_none());
    }

    #[gpui::test]
    fn the_twistie_is_moved_3_px_right_as_in_vscode(cx: &mut TestAppContext) {
        let (_dir, _explorer, cx) = explorer(cx);
        let row = bounds(cx, "explorer-row-src").unwrap();
        let chevron = bounds(cx, "explorer-chevron-src").unwrap();
        // `tree.css` moves `.monaco-tl-twistie` with `transform: translateX(3px)`, which leaves
        // the icon where it was.
        assert_eq!(chevron.origin.x, row.origin.x + px(INDENT + TWISTIE_SHIFT));
    }

    #[gpui::test]
    fn a_click_opens_a_folder_and_another_closes_it(cx: &mut TestAppContext) {
        let (_dir, _explorer, cx) = explorer(cx);
        let folder = bounds(cx, "explorer-row-src").unwrap();
        cx.simulate_click(folder.center(), Modifiers::none());
        cx.run_until_parked();
        let inside = bounds(cx, "explorer-row-lib.rs").unwrap();
        assert_eq!(inside.origin.y, folder.origin.y + px(ROW_HEIGHT));
        cx.simulate_click(folder.center(), Modifiers::none());
        cx.run_until_parked();
        assert!(bounds(cx, "explorer-row-lib.rs").is_none());
    }

    #[gpui::test]
    fn a_folder_that_could_not_be_listed_is_listed_again_when_it_is_opened(
        cx: &mut TestAppContext,
    ) {
        let (dir, _explorer, cx) = explorer(cx);
        let src = dir.path().join("src");
        fs::remove_dir_all(&src).unwrap();
        let folder = bounds(cx, "explorer-row-src").unwrap();
        cx.simulate_click(folder.center(), Modifiers::none());
        cx.run_until_parked();
        assert!(bounds(cx, "explorer-row-lib.rs").is_none());
        cx.simulate_click(folder.center(), Modifiers::none());
        fs::create_dir(&src).unwrap();
        fs::write(src.join("lib.rs"), "").unwrap();
        cx.simulate_click(folder.center(), Modifiers::none());
        cx.run_until_parked();
        assert!(bounds(cx, "explorer-row-lib.rs").is_some());
    }

    #[gpui::test]
    fn a_click_on_a_file_asks_to_open_it(cx: &mut TestAppContext) {
        let (dir, explorer, cx) = explorer(cx);
        let opened = std::rc::Rc::new(std::cell::RefCell::new(None));
        let seen = opened.clone();
        cx.update(|_, cx| {
            cx.subscribe(&explorer, move |_, event: &ExplorerEvent, _| {
                if let ExplorerEvent::OpenFile { path, .. } = event {
                    *seen.borrow_mut() = Some(path.clone());
                }
            })
            .detach();
        });
        let file = bounds(cx, "explorer-row-README.md").unwrap();
        cx.simulate_click(file.center(), Modifiers::none());
        assert_eq!(*opened.borrow(), Some(dir.path().join("README.md")));
    }

    #[gpui::test]
    fn compact_folders_share_a_row_and_follow_the_settings(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join("a/b/c")).unwrap();
        fs::write(dir.path().join("a/b/c/x.rs"), "").unwrap();
        fs::write(dir.path().join("Thumbs.db"), "").unwrap();
        fs::write(dir.path().join("main.rs"), "").unwrap();
        let root = dir.path().to_owned();
        let (explorer, cx) = cx.add_window_view(|_, cx| {
            let mut explorer = Explorer::new(Arc::new(backend::LocalBackend), cx);
            explorer.set_root(Some(root), &[], 0.0, cx);
            explorer
        });
        cx.simulate_resize(size(px(300.0), px(400.0)));
        cx.run_until_parked();
        // `Thumbs.db` is excluded. What is in `a` is not known until it opens, as in VS Code.
        assert!(bounds(cx, "explorer-row-Thumbs.db").is_none());
        let row = bounds(cx, "explorer-row-a").unwrap();
        cx.simulate_click(row.center(), Modifiers::none());
        cx.run_until_parked();
        // `a` and `b` each have one folder in them: one row, open.
        assert!(bounds(cx, "explorer-row-a/b/c").is_some());
        assert!(bounds(cx, "explorer-row-x.rs").is_some());

        let settings = Settings::parse(
            r#"{ "explorer.compactFolders": false, "files.exclude": { "**/Thumbs.db": false } }"#,
        )
        .unwrap();
        explorer.update(cx, |explorer, cx| explorer.set_settings(&settings, cx));
        cx.run_until_parked();
        assert!(bounds(cx, "explorer-row-a").is_some());
        assert!(bounds(cx, "explorer-row-b").is_some());
        assert!(bounds(cx, "explorer-row-Thumbs.db").is_some());
    }
}
