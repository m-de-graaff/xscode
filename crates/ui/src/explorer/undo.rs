//! Undo and Redo of what the explorer did to files, as VS Code 1.150.0's `bulkFileEdits.ts`
//! (each operation returns the one that takes it back), `undoRedoService.ts` (a question before
//! an undo that asks for one: "Would you like to undo '…'?") and `files.contribution.ts` (Ctrl+Z
//! and Ctrl+Y in the explorer, with `explorer.enableUndo`). Which undos ask follows
//! `explorer.confirmUndo`, as `fileActions.ts` and `explorerViewer.ts` set `confirmBeforeUndo`:
//! a new file or folder always; a paste or a copy dropped unless `light`; a rename or a move only
//! with `verbose`; a delete never. A deleted file comes back with what was in it when it is at
//! most 5 MB; a deleted folder comes back empty. An undone copy is copied again by Redo.
//! (MIT, Copyright (c) Microsoft Corporation.)

use std::path::{Path, PathBuf};
use std::sync::Arc;

use backend::{Backend, ChangeKind, Expected, FileChange, FileError, WriteOptions};
use gpui::{AppContext, AsyncWindowContext, Context, WeakEntity, Window};
use settings::UndoConfirm;

use super::operations::Transfer;
use super::{Explorer, ExplorerEvent};
use crate::files::ask;
use crate::notifications;

/// `MAX_UNDO_FILE_SIZE`: a larger deleted file does not come back.
pub const MAX_UNDO_FILE_SIZE: u64 = 5_000_000;

/// One change to the files, which can be done again or taken back.
#[derive(Debug, Clone, PartialEq)]
pub enum FileOp {
    /// Makes a file, with what it held, or a folder.
    Create {
        path: PathBuf,
        folder: bool,
        contents: Vec<u8>,
    },
    /// Deletes what an undo makes go: a new item, or a copy.
    Remove {
        path: PathBuf,
        folder: bool,
    },
    Move {
        from: PathBuf,
        to: PathBuf,
    },
    Copy {
        from: PathBuf,
        to: PathBuf,
        folder: bool,
    },
    /// Deletes a copy, which Redo copies again.
    Uncopy {
        from: PathBuf,
        to: PathBuf,
        folder: bool,
    },
}

/// What takes one command back, under the name an undo is asked about. The operations are in
/// the order the command did them; they are taken back from the last.
#[derive(Debug, Clone, PartialEq)]
pub struct UndoElement {
    pub label: String,
    pub ops: Vec<FileOp>,
    pub confirm: bool,
}

/// What can be undone and redone, the last at the end.
#[derive(Debug, Default)]
pub struct UndoStack {
    undo: Vec<UndoElement>,
    redo: Vec<UndoElement>,
}

/// The kind of command, for `explorer.confirmUndo`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    Create,
    Copy,
    Move,
    Delete,
}

/// Whether undoing `kind` asks first.
pub fn confirms(kind: Kind, level: UndoConfirm) -> bool {
    match kind {
        Kind::Create => true,
        Kind::Copy => level != UndoConfirm::Light,
        Kind::Move => level == UndoConfirm::Verbose,
        Kind::Delete => false,
    }
}

fn name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// `Delete {0}` and `Delete {0} files`, and the same for the others.
pub fn label(verb: &str, paths: &[PathBuf]) -> String {
    match paths {
        [one] => format!("{verb} {}", name(one)),
        _ => format!("{verb} {} files", paths.len()),
    }
}

/// `getFileOrFolderLabelSuffix`: a name, or a count of files, folders, or both.
pub fn suffix(items: &[(PathBuf, bool)]) -> String {
    match items {
        [(path, _)] => name(path),
        _ if items.iter().all(|(_, folder)| *folder) => format!("{} folders", items.len()),
        _ if items.iter().all(|(_, folder)| !*folder) => format!("{} files", items.len()),
        _ => format!("{} files and folders", items.len()),
    }
}

impl UndoStack {
    /// A command was done: it can be undone, and what was undone can no longer be redone.
    pub fn push(&mut self, element: UndoElement) {
        if !element.ops.is_empty() {
            self.undo.push(element);
            self.redo.clear();
        }
    }
}

/// Does the operation and returns the one that takes it back.
async fn run(
    backend: &Arc<dyn Backend>,
    op: &FileOp,
    cx: &mut AsyncWindowContext,
) -> Result<FileOp, FileError> {
    Ok(match op {
        FileOp::Create {
            path,
            folder,
            contents,
        } => {
            if *folder {
                cx.background_spawn(backend.create_folder(path)).await?;
            } else {
                let options = WriteOptions {
                    expected: Expected::Missing,
                    unlock: false,
                };
                let write = backend.write(path, contents.clone(), options);
                cx.background_spawn(write).await?;
            }
            FileOp::Remove {
                path: path.clone(),
                folder: *folder,
            }
        }
        FileOp::Remove { path, folder } => {
            delete(backend, path, cx).await?;
            FileOp::Create {
                path: path.clone(),
                folder: *folder,
                contents: Vec::new(),
            }
        }
        FileOp::Move { from, to } => {
            cx.background_spawn(backend.rename(from, to, false)).await?;
            FileOp::Move {
                from: to.clone(),
                to: from.clone(),
            }
        }
        FileOp::Copy { from, to, folder } => {
            cx.background_spawn(backend.copy(from, to, false)).await?;
            FileOp::Uncopy {
                from: from.clone(),
                to: to.clone(),
                folder: *folder,
            }
        }
        FileOp::Uncopy { from, to, folder } => {
            delete(backend, to, cx).await?;
            FileOp::Copy {
                from: from.clone(),
                to: to.clone(),
                folder: *folder,
            }
        }
    })
}

/// An undo deletes to the Recycle Bin, as VS Code does (`files.enableTrash`), or for good when
/// there is none.
async fn delete(
    backend: &Arc<dyn Backend>,
    path: &Path,
    cx: &mut AsyncWindowContext,
) -> Result<(), FileError> {
    match cx.background_spawn(backend.delete(path, true)).await {
        Err(FileError::NoTrash(_)) => cx.background_spawn(backend.delete(path, false)).await,
        done => done,
    }
}

/// What a delete needs to be undone: each file's contents, when not too large, or the folder.
pub async fn before_delete(
    backend: &Arc<dyn Backend>,
    items: &[(PathBuf, bool)],
    cx: &mut AsyncWindowContext,
) -> Vec<FileOp> {
    let mut ops = Vec::new();
    for (path, folder) in items {
        if *folder {
            ops.push(FileOp::Create {
                path: path.clone(),
                folder: true,
                contents: Vec::new(),
            });
            continue;
        }
        let Ok(stat) = cx.background_spawn(backend.stat(path)).await else {
            continue;
        };
        if stat.size > MAX_UNDO_FILE_SIZE {
            continue;
        }
        if let Ok(content) = cx.background_spawn(backend.read(path)).await {
            ops.push(FileOp::Create {
                path: path.clone(),
                folder: false,
                contents: content.bytes,
            });
        }
    }
    ops
}

impl Explorer {
    /// A command was done: `ops` take it back.
    pub(super) fn record(&mut self, label: String, kind: Kind, ops: Vec<FileOp>) {
        let confirm = confirms(kind, self.options.confirm_undo);
        self.undo_stack.push(UndoElement {
            label,
            ops,
            confirm,
        });
    }

    /// Items were moved or copied by a paste or a drop.
    pub(super) fn record_transfer(&mut self, label: String, moved: bool, items: &[Transfer]) {
        let ops = items
            .iter()
            .map(
                |Transfer {
                     from,
                     to,
                     is_folder,
                 }| {
                    if moved {
                        FileOp::Move {
                            from: to.clone(),
                            to: from.clone(),
                        }
                    } else {
                        FileOp::Uncopy {
                            from: from.clone(),
                            to: to.clone(),
                            folder: *is_folder,
                        }
                    }
                },
            )
            .collect();
        let kind = if moved { Kind::Move } else { Kind::Copy };
        self.record(label, kind, ops);
    }

    /// `undo` and `redo` with the keyboard in the explorer. False when there is nothing to do
    /// or `explorer.enableUndo` is off, so that the command goes on.
    pub(super) fn undo_redo(
        &mut self,
        redo: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.options.enable_undo {
            return false;
        }
        let stack = if redo {
            &mut self.undo_stack.redo
        } else {
            &mut self.undo_stack.undo
        };
        let Some(element) = stack.pop() else {
            return false;
        };
        let backend = self.backend.clone();
        cx.spawn_in(window, async move |explorer, cx| {
            apply(&explorer, &backend, element, redo, cx).await;
        })
        .detach();
        true
    }

    /// What an undo or redo did: the tree shows it, and the window learns of moves and deletes.
    fn undone(&mut self, done: &[FileOp], cx: &mut Context<Self>) {
        let mut changes = Vec::new();
        let mut gone = Vec::new();
        for op in done {
            match op {
                FileOp::Create { path, .. } | FileOp::Copy { to: path, .. } => {
                    changes.push(FileChange {
                        path: path.clone(),
                        kind: ChangeKind::Added,
                    });
                }
                FileOp::Remove { path, .. } | FileOp::Uncopy { to: path, .. } => {
                    changes.push(FileChange {
                        path: path.clone(),
                        kind: ChangeKind::Deleted,
                    });
                    gone.push(path.clone());
                }
                FileOp::Move { from, to } => {
                    if let Some(tree) = &mut self.tree {
                        tree.moved(from, to);
                    }
                    changes.push(FileChange {
                        path: from.clone(),
                        kind: ChangeKind::Deleted,
                    });
                    changes.push(FileChange {
                        path: to.clone(),
                        kind: ChangeKind::Added,
                    });
                    cx.emit(ExplorerEvent::Moved {
                        from: from.clone(),
                        to: to.clone(),
                    });
                }
            }
        }
        self.list_changed(&changes, cx);
        if !gone.is_empty() {
            cx.emit(ExplorerEvent::Deleted(gone));
        }
        cx.notify();
    }
}

/// Undoes or redoes `element`, after the question it asks for, and keeps what takes it back
/// on the other stack.
async fn apply(
    explorer: &WeakEntity<Explorer>,
    backend: &Arc<dyn Backend>,
    element: UndoElement,
    redo: bool,
    cx: &mut AsyncWindowContext,
) {
    if !redo && element.confirm {
        let message = format!("Would you like to undo '{}'?", element.label);
        if ask(cx, &message, None, &["Yes", "No"]).await != 0 {
            let _ = explorer.update(cx, |explorer, _| explorer.undo_stack.undo.push(element));
            return;
        }
    }
    let mut inverse = Vec::new();
    let mut done = Vec::new();
    let mut failed = None;
    // Taken back in the reverse order.
    for op in element.ops.iter().rev() {
        match run(backend, op, cx).await {
            Ok(back) => {
                inverse.push(back);
                done.push(op.clone());
            }
            Err(err) => {
                failed = Some(err);
                break;
            }
        }
    }
    let _ = explorer.update(cx, |explorer, cx| {
        explorer.undone(&done, cx);
        let back = UndoElement {
            label: element.label,
            ops: inverse,
            confirm: element.confirm,
        };
        if failed.is_none() && !back.ops.is_empty() {
            if redo {
                explorer.undo_stack.undo.push(back);
            } else {
                explorer.undo_stack.redo.push(back);
            }
        }
    });
    if let Some(err) = failed {
        notifications::show(notifications::error(err.to_string()), cx);
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use gpui::{Entity, TestAppContext, VisualTestContext};

    use super::*;
    use crate::explorer::operations::tests::NoBin;
    use crate::explorer::tests::{click_on, explorer, focus, keys};

    /// The explorer of `explorer()` without a Recycle Bin, with the keyboard.
    fn undoing(
        cx: &mut TestAppContext,
    ) -> (tempfile::TempDir, Entity<Explorer>, &mut VisualTestContext) {
        let (dir, explorer, cx) = explorer(cx);
        explorer.update(cx, |explorer, _| explorer.backend = Arc::new(NoBin));
        focus(&explorer, cx);
        (dir, explorer, cx)
    }

    #[gpui::test]
    fn a_rename_is_undone_and_redone_without_a_question(cx: &mut TestAppContext) {
        let (dir, _explorer, cx) = undoing(cx);
        keys(cx, "f2 ctrl-a");
        cx.simulate_input("NOTES.md");
        keys(cx, "enter");
        assert!(dir.path().join("NOTES.md").is_file());
        keys(cx, "ctrl-z");
        assert!(!cx.has_pending_prompt());
        assert!(dir.path().join("README.md").is_file());
        assert!(!dir.path().join("NOTES.md").exists());
        keys(cx, "ctrl-y");
        assert!(dir.path().join("NOTES.md").is_file());
        assert!(!dir.path().join("README.md").exists());
    }

    #[gpui::test]
    fn the_undo_of_a_new_file_asks_first(cx: &mut TestAppContext) {
        let (dir, _explorer, cx) = undoing(cx);
        click_on(cx, "explorer-new-file");
        cx.simulate_input("n.txt");
        keys(cx, "enter");
        let file = dir.path().join("n.txt");
        assert!(file.is_file());
        keys(cx, "ctrl-z");
        cx.simulate_prompt_answer("No");
        cx.run_until_parked();
        assert!(file.is_file());
        keys(cx, "ctrl-z");
        cx.simulate_prompt_answer("Yes");
        cx.run_until_parked();
        assert!(!file.exists());
    }

    #[gpui::test]
    fn deleted_files_come_back_with_their_contents_and_folders_empty(cx: &mut TestAppContext) {
        let (dir, _explorer, cx) = undoing(cx);
        let readme = dir.path().join("README.md");
        fs::write(&readme, "hello").unwrap();
        keys(cx, "shift-delete");
        cx.simulate_prompt_answer("Delete");
        cx.run_until_parked();
        assert!(!readme.exists());
        keys(cx, "ctrl-z");
        assert!(!cx.has_pending_prompt());
        assert_eq!(fs::read_to_string(&readme).unwrap(), "hello");
        click_on(cx, "explorer-row-src");
        keys(cx, "shift-delete");
        cx.simulate_prompt_answer("Delete");
        cx.run_until_parked();
        keys(cx, "ctrl-z");
        let src = dir.path().join("src");
        assert!(src.is_dir());
        assert_eq!(fs::read_dir(&src).unwrap().count(), 0);
    }

    #[gpui::test]
    fn a_pasted_copy_is_taken_back_after_a_question_and_redo_copies_again(cx: &mut TestAppContext) {
        let (dir, _explorer, cx) = undoing(cx);
        keys(cx, "ctrl-c ctrl-v");
        let copy = dir.path().join("README copy.md");
        assert!(copy.is_file());
        keys(cx, "ctrl-z");
        cx.simulate_prompt_answer("Yes");
        cx.run_until_parked();
        assert!(!copy.exists());
        keys(cx, "ctrl-y");
        assert!(!cx.has_pending_prompt());
        assert!(copy.is_file());
    }

    #[gpui::test]
    fn without_enable_undo_the_keys_do_nothing_here(cx: &mut TestAppContext) {
        let (dir, explorer, cx) = undoing(cx);
        explorer.update(cx, |explorer, _| explorer.options.enable_undo = false);
        keys(cx, "f2 ctrl-a");
        cx.simulate_input("NOTES.md");
        keys(cx, "enter");
        keys(cx, "ctrl-z");
        assert!(dir.path().join("NOTES.md").is_file());
        explorer.update(cx, |explorer, _| explorer.options.enable_undo = true);
        keys(cx, "ctrl-z");
        assert!(dir.path().join("README.md").is_file());
    }

    #[test]
    fn which_undos_ask_first() {
        use UndoConfirm::{Default, Light, Verbose};
        assert!(confirms(Kind::Create, Light));
        assert!(confirms(Kind::Copy, Default) && !confirms(Kind::Copy, Light));
        assert!(confirms(Kind::Move, Verbose) && !confirms(Kind::Move, Default));
        assert!(!confirms(Kind::Delete, Verbose));
    }

    #[test]
    fn suffixes_count_files_and_folders() {
        let file = (PathBuf::from("/w/a.txt"), false);
        let folder = (PathBuf::from("/w/src"), true);
        assert_eq!(suffix(std::slice::from_ref(&file)), "a.txt");
        assert_eq!(suffix(&[folder.clone(), folder.clone()]), "2 folders");
        assert_eq!(suffix(&[file.clone(), file.clone()]), "2 files");
        assert_eq!(suffix(&[file, folder]), "2 files and folders");
    }

    #[test]
    fn labels_name_one_item_or_count_them() {
        let one = [PathBuf::from("/w/a.txt")];
        assert_eq!(label("Delete", &one), "Delete a.txt");
        let two = [PathBuf::from("/w/a"), PathBuf::from("/w/b")];
        assert_eq!(label("Paste", &two), "Paste 2 files");
    }
}
