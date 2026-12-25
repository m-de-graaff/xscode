//! Delete, Cut, Copy and Paste in the explorer, as VS Code 1.150.0's `fileActions.ts`
//! (`deleteFiles`, `getMoveToTrashMessage`, `getDeleteMessage`, `pasteFileHandler`,
//! `findValidPasteFileTarget`, `askForOverwrite`) and `dialogs.ts` (`getFileNamesMessage`).
//! Delete moves to the Recycle Bin after a question, Shift+Delete deletes for good after a
//! stronger one; when the Recycle Bin fails, a permanent delete is offered. Cut and copied items
//! are kept by the explorer, not on the system clipboard; cut ones are drawn at half opacity
//! until they are pasted or Escape is pressed. (MIT, Copyright (c) Microsoft Corporation.)

use std::path::{Path, PathBuf};

use backend::{ChangeKind, FileChange, FileError, relative};
use gpui::{AppContext, AsyncWindowContext, Context, WeakEntity, Window};
use settings::IncrementalNaming;

use super::names::increment_name;
use super::{Explorer, ExplorerEvent, undo};
use crate::files::ask;
use crate::notifications;

/// `MAX_CONFIRM_FILES`: more names than this are counted, not listed.
const MAX_CONFIRM_FILES: usize = 10;

/// What the explorer holds after Cut or Copy.
#[derive(Debug, Clone, PartialEq)]
pub struct Clipboard {
    pub paths: Vec<PathBuf>,
    pub cut: bool,
}

/// An item to delete or paste: its path, and whether it is a folder.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub path: PathBuf,
    pub is_folder: bool,
}

/// An item that was moved or copied: where from, and where to.
#[derive(Debug, Clone, PartialEq)]
pub struct Transfer {
    pub from: PathBuf,
    pub to: PathBuf,
    pub is_folder: bool,
}

fn name(path: &Path) -> String {
    path.file_name()
        .map_or_else(|| path.to_string_lossy(), |name| name.to_string_lossy())
        .into_owned()
}

/// `resources.distinctParents`: leaves out what is in another item.
pub fn distinct_parents(items: Vec<Item>) -> Vec<Item> {
    let paths: Vec<PathBuf> = items.iter().map(|item| item.path.clone()).collect();
    items
        .into_iter()
        .filter(|item| {
            !paths
                .iter()
                .any(|other| *other != item.path && relative(other, &item.path).is_some())
        })
        .collect()
}

/// `getFileNamesMessage`
pub(super) fn file_names(items: &[Item]) -> String {
    let mut lines: Vec<String> = items
        .iter()
        .take(MAX_CONFIRM_FILES)
        .map(|item| name(&item.path))
        .collect();
    match items.len().saturating_sub(MAX_CONFIRM_FILES) {
        0 => {}
        1 => lines.push("...1 additional file not shown".into()),
        more => lines.push(format!("...{more} additional files not shown")),
    }
    lines.push(String::new());
    lines.join("\n")
}

/// The question before a delete: `getMoveToTrashMessage` and `getDeleteMessage`.
pub fn delete_message(items: &[Item], to_trash: bool) -> (String, String) {
    let permanently = if to_trash { "" } else { "permanently " };
    let folders = items.iter().any(|item| item.is_folder);
    let files = items.iter().any(|item| !item.is_folder);
    let count = items.len();
    if folders && files {
        return (
            format!(
                "Are you sure you want to {permanently}delete the following {count} \
                 files/directories and their contents?"
            ),
            file_names(items),
        );
    }
    if count > 1 {
        let what = if items[0].is_folder {
            "directories and their contents"
        } else {
            "files"
        };
        return (
            format!("Are you sure you want to {permanently}delete the following {count} {what}?"),
            file_names(items),
        );
    }
    let item_name = name(&items[0].path);
    if items[0].is_folder {
        return (
            format!("Are you sure you want to {permanently}delete '{item_name}' and its contents?"),
            String::new(),
        );
    }
    (
        format!("Are you sure you want to {permanently}delete '{item_name}'?"),
        String::new(),
    )
}

/// What a permanent delete adds: folders cannot be restored, files can with Undo.
fn delete_detail(items: &[Item]) -> &'static str {
    if items.iter().any(|item| item.is_folder) {
        "This action is irreversible!"
    } else if items.len() > 1 {
        "You can restore these files using the Undo command."
    } else {
        "You can restore this file using the Undo command."
    }
}

/// The question about unsaved changes in what is deleted.
fn dirty_message(items: &[Item], dirty: usize) -> String {
    if items.len() > 1 {
        "You are deleting files with unsaved changes. Do you want to continue?".into()
    } else if items[0].is_folder && dirty == 1 {
        format!(
            "You are deleting a folder {} with unsaved changes in 1 file. Do you want to \
             continue?",
            name(&items[0].path)
        )
    } else if items[0].is_folder {
        format!(
            "You are deleting a folder {} with unsaved changes in {dirty} files. Do you want \
             to continue?",
            name(&items[0].path)
        )
    } else {
        format!(
            "You are deleting {} with unsaved changes. Do you want to continue?",
            name(&items[0].path)
        )
    }
}

impl Explorer {
    /// The items a command works on: the selection when the focus is in it, else the focused
    /// row (`explorerService.getContext`).
    pub(super) fn context_items(&self) -> Vec<Item> {
        let rows = self.rows();
        let item = |path: &Path| {
            rows.iter().find(|row| row.path == path).map(|row| Item {
                path: row.path.clone(),
                is_folder: row.is_folder,
            })
        };
        let selected = self.selection.selected();
        match self.selection.focused() {
            Some(focused) if !selected.iter().any(|path| path == focused) => {
                item(focused).into_iter().collect()
            }
            _ => selected.iter().filter_map(|path| item(path)).collect(),
        }
    }

    /// `moveFileToTrash` and `deleteFile`
    pub fn delete(&mut self, to_trash: bool, window: &mut Window, cx: &mut Context<Self>) {
        let items = distinct_parents(self.context_items());
        if items.is_empty() {
            return;
        }
        let dirty = self
            .unsaved
            .iter()
            .filter(|unsaved| {
                items
                    .iter()
                    .any(|item| relative(&item.path, unsaved).is_some())
            })
            .count();
        let confirm = self.options.confirm_delete;
        // As VS Code asks each file system (`FileSystemProviderCapabilities.Trash`).
        let to_trash = to_trash && items.iter().all(|item| self.backend.has_trash(&item.path));
        cx.spawn_in(window, async move |explorer, cx| {
            delete_items(&explorer, items, to_trash, dirty, confirm, cx).await;
        })
        .detach();
    }

    /// `filesExplorer.copy` and `filesExplorer.cut`
    pub fn copy(&mut self, cut: bool, cx: &mut Context<Self>) {
        let paths: Vec<PathBuf> = distinct_parents(self.context_items())
            .into_iter()
            .map(|item| item.path)
            .collect();
        if !paths.is_empty() {
            self.clipboard = Some(Clipboard { paths, cut });
            cx.notify();
        }
    }

    /// `filesExplorer.cancelCut`
    pub fn cancel_cut(&mut self, cx: &mut Context<Self>) {
        if self
            .clipboard
            .as_ref()
            .is_some_and(|clipboard| clipboard.cut)
        {
            self.clipboard = None;
            cx.notify();
        }
    }

    /// Whether a row is drawn as cut.
    pub(super) fn is_cut(&self, path: &Path) -> bool {
        self.clipboard
            .as_ref()
            .is_some_and(|clipboard| clipboard.cut && clipboard.paths.iter().any(|p| p == path))
    }

    /// `filesExplorer.paste`: into the focused folder, or the folder of the focused file.
    pub fn paste(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(tree), Some(clipboard)) = (&self.tree, self.clipboard.clone()) else {
            return;
        };
        if self.edit.is_some() {
            return;
        }
        let element = self.context_items().into_iter().next().unwrap_or(Item {
            path: tree.root().to_owned(),
            is_folder: true,
        });
        let naming = self.options.incremental_naming;
        let backend = self.backend.clone();
        cx.spawn_in(window, async move |explorer, cx| {
            let pasted = paste_items(&backend, &element, &clipboard, naming, cx).await;
            let _ = explorer.update_in(cx, |explorer, _, cx| {
                if clipboard.cut {
                    explorer.clipboard = None;
                }
                let targets: Vec<PathBuf> = pasted.iter().map(|item| item.to.clone()).collect();
                let label = undo::label(if clipboard.cut { "Move" } else { "Paste" }, &targets);
                explorer.record_transfer(label, clipboard.cut, &pasted);
                explorer.pasted(&clipboard, &pasted, cx);
            });
        })
        .detach();
    }

    /// Shows what was pasted, selected; one file opens without taking the keyboard.
    fn pasted(&mut self, clipboard: &Clipboard, pasted: &[Transfer], cx: &mut Context<Self>) {
        self.transferred(clipboard.cut, pasted, cx);
        if let Some(Transfer { to, is_folder, .. }) = pasted.first() {
            if let Some(tree) = &mut self.tree {
                tree.reveal(to);
            }
            self.list_wanted(cx);
            self.selection.set(to);
            self.pending_reveal = Some(to.clone());
            if pasted.len() == 1 && !is_folder {
                cx.emit(ExplorerEvent::OpenFile {
                    path: to.clone(),
                    focus_editor: false,
                });
            }
        }
        cx.notify();
    }

    /// Items were moved (`moved`) or copied: the tree shows them where they are now, and the
    /// window learns where moved ones went.
    pub(super) fn transferred(&mut self, moved: bool, items: &[Transfer], cx: &mut Context<Self>) {
        let mut changes = Vec::new();
        for item in items {
            if moved {
                if let Some(tree) = &mut self.tree {
                    tree.moved(&item.from, &item.to);
                }
                changes.push(FileChange {
                    path: item.from.clone(),
                    kind: ChangeKind::Deleted,
                });
                cx.emit(ExplorerEvent::Moved {
                    from: item.from.clone(),
                    to: item.to.clone(),
                });
            }
            changes.push(FileChange {
                path: item.to.clone(),
                kind: ChangeKind::Added,
            });
        }
        self.list_changed(&changes, cx);
        cx.notify();
    }

    /// The items were deleted: they go from the tree, and the open file is closed if it was one.
    fn deleted(&mut self, items: &[Item], cx: &mut Context<Self>) {
        if items.is_empty() {
            return;
        }
        let changes: Vec<FileChange> = items
            .iter()
            .map(|item| FileChange {
                path: item.path.clone(),
                kind: ChangeKind::Deleted,
            })
            .collect();
        self.list_changed(&changes, cx);
        if let Some(clipboard) = &mut self.clipboard {
            clipboard.paths.retain(|path| {
                !items
                    .iter()
                    .any(|item| relative(&item.path, path).is_some())
            });
        }
        cx.emit(ExplorerEvent::Deleted(
            items.iter().map(|item| item.path.clone()).collect(),
        ));
        cx.notify();
    }
}

/// `deleteFiles`: asks, deletes, and offers a permanent delete when the Recycle Bin fails.
async fn delete_items(
    explorer: &WeakEntity<Explorer>,
    items: Vec<Item>,
    mut to_trash: bool,
    dirty: usize,
    confirm: bool,
    cx: &mut AsyncWindowContext,
) {
    let primary = |to_trash: bool| {
        if !to_trash {
            "Delete"
        } else if cfg!(windows) {
            "Move to Recycle Bin"
        } else {
            "Move to Trash"
        }
    };
    let mut skip_confirm = false;
    if dirty > 0 {
        let message = dirty_message(&items, dirty);
        let detail = "Your changes will be lost if you don't save them.";
        if ask(cx, &message, Some(detail), &[primary(to_trash), "Cancel"]).await != 0 {
            return;
        }
        skip_confirm = true;
    }
    if !skip_confirm && confirm {
        let (message, mut detail) = delete_message(&items, to_trash);
        if !detail.is_empty() {
            detail.push('\n');
        }
        if !to_trash {
            detail.push_str(delete_detail(&items));
        } else if cfg!(windows) {
            detail.push_str(if items.len() > 1 {
                "You can restore these files from the Recycle Bin."
            } else {
                "You can restore this file from the Recycle Bin."
            });
        } else {
            detail.push_str(if items.len() > 1 {
                "You can restore these files from the Trash."
            } else {
                "You can restore this file from the Trash."
            });
        }
        if ask(cx, &message, Some(&detail), &[primary(to_trash), "Cancel"]).await != 0 {
            return;
        }
    }
    let Ok(backend) = explorer.read_with(cx, |explorer, _| explorer.backend.clone()) else {
        return;
    };
    // What brings them back: the contents of files, and empty folders.
    let pairs: Vec<(PathBuf, bool)> = items
        .iter()
        .map(|item| (item.path.clone(), item.is_folder))
        .collect();
    let restore = undo::before_delete(&backend, &pairs, cx).await;
    loop {
        let mut done = Vec::new();
        let mut failed = None;
        for item in &items {
            match cx
                .background_spawn(backend.delete(&item.path, to_trash))
                .await
            {
                Ok(()) | Err(FileError::NotFound) => done.push(item.clone()),
                Err(err) => {
                    failed = Some(err);
                    break;
                }
            }
        }
        let _ = explorer.update(cx, |explorer, cx| {
            let paths: Vec<PathBuf> = done.iter().map(|item| item.path.clone()).collect();
            let ops = restore
                .iter()
                .filter(
                    |op| matches!(op, undo::FileOp::Create { path, .. } if paths.contains(path)),
                )
                .cloned()
                .collect();
            if !paths.is_empty() {
                explorer.record(undo::label("Delete", &paths), undo::Kind::Delete, ops);
            }
            explorer.deleted(&done, cx);
        });
        let Some(err) = failed else { return };
        let (message, detail, button) = if to_trash {
            let message = if cfg!(windows) {
                "Failed to delete using the Recycle Bin. Do you want to permanently delete instead?"
            } else {
                "Failed to delete using the Trash. Do you want to permanently delete instead?"
            };
            (
                message.to_owned(),
                Some(delete_detail(&items)),
                "Delete Permanently",
            )
        } else {
            (err.to_string(), None, "Retry")
        };
        if ask(cx, &message, detail, &[button, "Cancel"]).await != 0 {
            return;
        }
        to_trash = false;
    }
}

/// `pasteFileHandler` for files the explorer holds: each goes into the folder, under a free name
/// for a copy. Returns where each went.
pub(super) async fn paste_items(
    backend: &std::sync::Arc<dyn backend::Backend>,
    element: &Item,
    clipboard: &Clipboard,
    naming: IncrementalNaming,
    cx: &mut AsyncWindowContext,
) -> Vec<Transfer> {
    let mut pasted = Vec::new();
    for source in &clipboard.paths {
        if element.path != *source && relative(source, &element.path).is_some() {
            let message = "File to paste is an ancestor of the destination folder";
            notifications::show(notifications::error(message), cx);
            return pasted;
        }
        let Ok(stat) = cx.background_spawn(backend.stat(source)).await else {
            continue;
        };
        // Pasted onto itself, a copy goes next to it.
        let folder = if element.path == *source || !element.is_folder {
            element.path.parent().unwrap_or(&element.path).to_owned()
        } else {
            element.path.clone()
        };
        let mut file_name = name(source);
        let mut target = folder.join(&file_name);
        let mut overwrite = false;
        if naming == IncrementalNaming::Disabled {
            if cx.background_spawn(backend.stat(&target)).await.is_ok() {
                let message = format!(
                    "A file or folder with the name '{file_name}' already exists in the \
                     destination folder. Do you want to replace it?"
                );
                if ask(cx, &message, None, &["Replace", "Cancel"]).await != 0 {
                    continue;
                }
            }
            overwrite = true;
        } else if !clipboard.cut {
            while cx.background_spawn(backend.stat(&target)).await.is_ok() {
                file_name = increment_name(&file_name, stat.is_folder, naming);
                target = folder.join(&file_name);
            }
        }
        if clipboard.cut && target == *source {
            continue;
        }
        let done = if clipboard.cut {
            cx.background_spawn(backend.rename(source, &target, overwrite))
                .await
        } else {
            cx.background_spawn(backend.copy(source, &target, overwrite))
                .await
        };
        match done {
            Ok(()) => pasted.push(Transfer {
                from: source.clone(),
                to: target,
                is_folder: stat.is_folder,
            }),
            Err(err) => {
                notifications::show(notifications::error(err.to_string()), cx);
                return pasted;
            }
        }
    }
    pasted
}

#[cfg(test)]
pub(crate) mod tests {
    use std::cell::RefCell;
    use std::fs;
    use std::rc::Rc;
    use std::sync::Arc;

    use backend::WriteOptions;
    use backend::{Backend, DirEntry, FileContent, FileStat, LocalBackend, Reply, Stat, Watch};
    use gpui::{Entity, TestAppContext, VisualTestContext};

    use super::*;
    use crate::explorer::tests::{bounds, click_on, explorer, focus, keys, selected};

    /// The local file system, with a Recycle Bin that always fails, so no test fills the real one.
    pub(crate) struct NoBin;

    impl Backend for NoBin {
        fn read(&self, path: &Path) -> Reply<FileContent> {
            LocalBackend.read(path)
        }

        fn write(&self, path: &Path, bytes: Vec<u8>, options: WriteOptions) -> Reply<FileStat> {
            LocalBackend.write(path, bytes, options)
        }

        fn list(&self, path: &Path) -> Reply<Vec<DirEntry>> {
            LocalBackend.list(path)
        }

        fn stat(&self, path: &Path) -> Reply<Stat> {
            LocalBackend.stat(path)
        }

        fn create_folder(&self, path: &Path) -> Reply<()> {
            LocalBackend.create_folder(path)
        }

        fn rename(&self, from: &Path, to: &Path, overwrite: bool) -> Reply<()> {
            LocalBackend.rename(from, to, overwrite)
        }

        fn copy(&self, from: &Path, to: &Path, overwrite: bool) -> Reply<()> {
            LocalBackend.copy(from, to, overwrite)
        }

        fn delete(&self, path: &Path, to_trash: bool) -> Reply<()> {
            if to_trash {
                return Box::pin(async { Err(FileError::NoTrash("no bin".into())) });
            }
            LocalBackend.delete(path, false)
        }

        fn has_trash(&self, _: &Path) -> bool {
            true
        }

        fn watch(&self, root: &Path, excludes: &[String]) -> Result<Watch, FileError> {
            LocalBackend.watch(root, excludes)
        }
    }

    const TO_BIN: &str = if cfg!(windows) {
        "Move to Recycle Bin"
    } else {
        "Move to Trash"
    };

    /// The explorer of `explorer()`, without a Recycle Bin, and what it deletes and moves.
    fn no_bin(
        cx: &mut TestAppContext,
    ) -> (
        tempfile::TempDir,
        Entity<Explorer>,
        Rc<RefCell<Vec<String>>>,
        &mut VisualTestContext,
    ) {
        let (dir, explorer, cx) = explorer(cx);
        explorer.update(cx, |explorer, _| explorer.backend = Arc::new(NoBin));
        let seen = Rc::new(RefCell::new(Vec::new()));
        let events = seen.clone();
        let root = dir.path().to_owned();
        let name = move |path: &Path| {
            path.strip_prefix(&root)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/")
        };
        cx.update(|_, cx| {
            cx.subscribe(&explorer, move |_, event: &ExplorerEvent, _| {
                let mut events = events.borrow_mut();
                match event {
                    ExplorerEvent::Deleted(paths) => {
                        events.extend(paths.iter().map(|path| format!("deleted {}", name(path))))
                    }
                    ExplorerEvent::Moved { from, to } => {
                        events.push(format!("moved {} to {}", name(from), name(to)))
                    }
                    ExplorerEvent::OpenFile { path, focus_editor } => {
                        events.push(format!("opened {} {focus_editor}", name(path)))
                    }
                    _ => {}
                }
            })
            .detach();
        });
        focus(&explorer, cx);
        (dir, explorer, seen, cx)
    }

    fn answer(cx: &mut VisualTestContext, button: &str) {
        assert!(cx.has_pending_prompt(), "no question for {button}");
        cx.simulate_prompt_answer(button);
        cx.run_until_parked();
    }

    #[gpui::test]
    fn delete_asks_and_offers_a_permanent_delete_when_the_recycle_bin_fails(
        cx: &mut TestAppContext,
    ) {
        let (dir, _explorer, seen, cx) = no_bin(cx);
        let readme = dir.path().join("README.md");
        // The open file is focused.
        keys(cx, "delete");
        answer(cx, TO_BIN);
        assert!(readme.exists());
        answer(cx, "Delete Permanently");
        assert!(!readme.exists());
        assert!(bounds(cx, "explorer-row-README.md").is_none());
        assert_eq!(*seen.borrow(), ["deleted README.md"]);
    }

    #[gpui::test]
    fn shift_delete_deletes_for_good_and_cancel_keeps_the_folder(cx: &mut TestAppContext) {
        let (dir, _explorer, seen, cx) = no_bin(cx);
        let src = dir.path().join("src");
        click_on(cx, "explorer-row-src");
        keys(cx, "shift-delete");
        answer(cx, "Cancel");
        assert!(src.exists());
        keys(cx, "shift-delete");
        answer(cx, "Delete");
        assert!(!src.exists());
        assert!(!cx.has_pending_prompt());
        assert_eq!(*seen.borrow(), ["deleted src"]);
    }

    #[gpui::test]
    fn unsaved_changes_are_asked_about_first_and_then_not_again(cx: &mut TestAppContext) {
        let (dir, explorer, _seen, cx) = no_bin(cx);
        let readme = dir.path().join("README.md");
        explorer.update(cx, |explorer, _| explorer.set_unsaved(vec![readme.clone()]));
        keys(cx, "shift-delete");
        // The question about the changes is the only one.
        answer(cx, "Delete");
        assert!(!cx.has_pending_prompt());
        assert!(!readme.exists());
    }

    #[gpui::test]
    fn without_confirm_delete_nothing_is_asked(cx: &mut TestAppContext) {
        let (dir, explorer, _seen, cx) = no_bin(cx);
        explorer.update(cx, |explorer, _| explorer.options.confirm_delete = false);
        keys(cx, "shift-delete");
        assert!(!cx.has_pending_prompt());
        assert!(!dir.path().join("README.md").exists());
    }

    #[gpui::test]
    fn copies_are_pasted_under_free_names_and_open(cx: &mut TestAppContext) {
        let (dir, explorer, seen, cx) = no_bin(cx);
        keys(cx, "ctrl-c");
        keys(cx, "ctrl-v");
        assert!(dir.path().join("README copy.md").is_file());
        assert!(bounds(cx, "explorer-row-README copy.md").is_some());
        assert_eq!(selected(&explorer, cx), ["README copy.md"]);
        // Pasting on the copy puts the next one beside it.
        keys(cx, "ctrl-v");
        assert!(dir.path().join("README copy 2.md").is_file());
        assert!(dir.path().join("README.md").is_file());
        assert_eq!(
            *seen.borrow(),
            [
                "opened README copy.md false",
                "opened README copy 2.md false"
            ]
        );
    }

    #[gpui::test]
    fn cut_items_are_moved_by_paste_and_escape_gives_up(cx: &mut TestAppContext) {
        let (dir, explorer, seen, cx) = no_bin(cx);
        let readme = dir.path().join("README.md");
        let cut = |explorer: &Entity<Explorer>, cx: &VisualTestContext| {
            explorer.read_with(cx, |explorer, _| explorer.is_cut(&readme))
        };
        keys(cx, "ctrl-x");
        assert!(cut(&explorer, cx));
        keys(cx, "escape");
        assert!(!cut(&explorer, cx));
        keys(cx, "ctrl-x");
        click_on(cx, "explorer-row-src");
        keys(cx, "ctrl-v");
        assert!(!readme.exists());
        assert!(dir.path().join("src").join("README.md").is_file());
        assert!(!cut(&explorer, cx));
        assert_eq!(
            *seen.borrow(),
            [
                "moved README.md to src/README.md",
                "opened src/README.md false"
            ]
        );
        // Nothing is left to paste.
        keys(cx, "ctrl-v");
        assert_eq!(seen.borrow().len(), 2);
    }

    #[gpui::test]
    fn a_folder_is_not_pasted_into_itself(cx: &mut TestAppContext) {
        let (dir, _explorer, _seen, cx) = no_bin(cx);
        click_on(cx, "explorer-row-src");
        keys(cx, "ctrl-c");
        // The click opened src: lib.rs, in it, is next.
        keys(cx, "down");
        keys(cx, "ctrl-v");
        // An error notification, not a question.
        assert!(!cx.has_pending_prompt());
        assert!(!dir.path().join("src").join("src").exists());
        assert_eq!(fs::read_dir(dir.path().join("src")).unwrap().count(), 1);
    }

    fn item(path: &str, is_folder: bool) -> Item {
        Item {
            path: PathBuf::from(path),
            is_folder,
        }
    }

    #[test]
    fn what_is_inside_another_item_is_left_out() {
        let items = vec![item("/a", true), item("/a/b.txt", false), item("/c", false)];
        let paths: Vec<PathBuf> = distinct_parents(items)
            .into_iter()
            .map(|i| i.path)
            .collect();
        assert_eq!(paths, [PathBuf::from("/a"), PathBuf::from("/c")]);
    }

    #[test]
    fn the_questions_before_a_delete() {
        let file = [item("/a.txt", false)];
        assert_eq!(
            delete_message(&file, true),
            (
                "Are you sure you want to delete 'a.txt'?".into(),
                String::new()
            )
        );
        assert_eq!(
            delete_message(&[item("/src", true)], false).0,
            "Are you sure you want to permanently delete 'src' and its contents?"
        );
        let both = [item("/src", true), item("/a.txt", false)];
        assert_eq!(
            delete_message(&both, true),
            (
                "Are you sure you want to delete the following 2 files/directories and their \
                 contents?"
                    .into(),
                "src\na.txt\n".into()
            )
        );
        let many: Vec<Item> = (0..12).map(|i| item(&format!("/f{i}"), false)).collect();
        let (message, detail) = delete_message(&many, false);
        assert_eq!(
            message,
            "Are you sure you want to permanently delete the following 12 files?"
        );
        assert!(detail.ends_with("f9\n...2 additional files not shown\n"));
    }
}
