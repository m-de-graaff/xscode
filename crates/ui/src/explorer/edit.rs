//! New File, New Folder and Rename in the explorer: a text box in the tree, in place of the
//! row's name or as a new row in the folder, as VS Code 1.150.0's `explorerView.ts`
//! (`setEditable`) and `fileActions.ts` (`NewFileAction`, `NewFolderAction`, `RenameAction`,
//! `validateFileName`). Enter makes the file or folder, Escape gives up, and leaving the box
//! makes it unless the name is wrong. A name with slashes makes the folders in it too. What is
//! wrong with a name shows under the box (`inputBox.css`: 12 px text on 17 px lines, 0.4 em
//! around it, a 1 px border).

use std::path::{Path, PathBuf};

use backend::{ChangeKind, Expected, FileChange, FileError, WriteOptions};
use gpui::{
    AppContext, Context, Entity, Focusable, FontWeight, HighlightStyle, StyledText, Subscription,
    Window, div, prelude::*, px, rgba,
};

use super::names::{self, Message, Severity};
use super::{Explorer, ExplorerEvent, undo};
use crate::colors::Colors;
use crate::notifications::{
    self,
    model::{Action, Actions},
};
use crate::text_field::{FieldEvent, TextField};

const MESSAGE_FONT: f32 = 12.0;
const MESSAGE_LINE: f32 = 17.0;
const MESSAGE_PADDING: f32 = 12.0 * 0.4;

#[derive(Debug, Clone, PartialEq)]
pub enum EditKind {
    NewFile,
    NewFolder,
    Rename(PathBuf),
}

/// The name being typed.
pub struct NameEdit {
    pub kind: EditKind,
    /// The folder the item is in.
    pub parent: PathBuf,
    pub field: Entity<TextField>,
    pub message: Option<Message>,
    _subscriptions: Vec<Subscription>,
}

impl NameEdit {
    /// The name the item had: empty for a new one.
    fn original(&self) -> String {
        match &self.kind {
            EditKind::Rename(path) => path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default(),
            _ => String::new(),
        }
    }
}

impl Explorer {
    /// The folder a new item goes in: the focused folder, the folder of the focused file, or the
    /// root.
    fn folder_for_new(&self) -> Option<PathBuf> {
        let tree = self.tree.as_ref()?;
        let focused = self.selection.focused().and_then(|path| {
            let row = self.rows().into_iter().find(|row| row.path == path)?;
            Some(if row.is_folder {
                row.path
            } else {
                row.path.parent()?.to_owned()
            })
        });
        Some(focused.unwrap_or_else(|| tree.root().to_owned()))
    }

    /// `explorer.newFile` and `explorer.newFolder`
    pub fn start_new(&mut self, folder: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(parent) = self.folder_for_new() else {
            return;
        };
        if let Some(tree) = &mut self.tree {
            tree.set_expanded(std::slice::from_ref(&parent), true);
        }
        self.list_wanted(cx);
        let kind = if folder {
            EditKind::NewFolder
        } else {
            EditKind::NewFile
        };
        self.start_edit(kind, parent, "", window, cx);
    }

    /// `renameFile`: the focused row.
    pub fn start_rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(path) = self.selection.focused().map(Path::to_owned) else {
            return;
        };
        let Some(row) = self.rows().into_iter().find(|row| row.path == path) else {
            return;
        };
        let (Some(parent), Some(name)) = (path.parent(), path.file_name()) else {
            return;
        };
        let name = name.to_string_lossy().into_owned();
        self.start_edit(
            EditKind::Rename(path.clone()),
            parent.to_owned(),
            &name,
            window,
            cx,
        );
        // A file's name is selected without its extension, as VS Code's first F2.
        let end = match name.rfind('.') {
            Some(dot) if !row.is_folder && dot > 0 => name[..dot].chars().count(),
            _ => name.chars().count(),
        };
        if let Some(edit) = &self.edit {
            edit.field
                .update(cx, |field, cx| field.select_chars(0..end, cx));
        }
    }

    fn start_edit(
        &mut self,
        kind: EditKind,
        parent: PathBuf,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let field = cx.new(|cx| {
            let mut field = TextField::new("", "explorerInputFocus", cx);
            field.set_text(text, cx);
            field
        });
        let changed = cx.subscribe(&field, |explorer, _, event: &FieldEvent, cx| {
            if matches!(event, FieldEvent::Changed) {
                explorer.validate_edit(cx);
            }
        });
        let focus = field.read(cx).focus_handle(cx);
        let left = cx.on_focus_out(&focus, window, |explorer, _, window, cx| {
            // Leaving the box makes the item unless the name is wrong.
            let wrong = explorer
                .edit
                .as_ref()
                .and_then(|edit| edit.message.as_ref())
                .is_some_and(|message| message.severity == Severity::Error);
            if wrong {
                explorer.cancel_edit(window, cx);
            } else {
                explorer.accept_edit(window, cx);
            }
        });
        field.update(cx, |field, cx| field.focus_and_select(window, cx));
        self.edit = Some(NameEdit {
            kind,
            parent,
            field,
            message: None,
            _subscriptions: vec![changed, left],
        });
        cx.notify();
    }

    /// What is wrong with the name typed, if anything.
    fn validate_edit(&mut self, cx: &mut Context<Self>) {
        let Some(edit) = &self.edit else { return };
        let name = edit.field.read(cx).text();
        let tree = self.tree.as_ref();
        let ignore_case = backend::ignores_case(&edit.parent);
        let exists =
            |name: &str| tree.is_some_and(|tree| tree.has_child(&edit.parent, name, ignore_case));
        let message = names::validate(&name, &edit.original(), exists, cfg!(windows));
        if let Some(edit) = &mut self.edit {
            edit.message = message;
        }
        cx.notify();
    }

    /// Escape: nothing is made or renamed.
    pub(super) fn cancel_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.edit.take().is_some() {
            window.focus(&self.focus, cx);
            cx.notify();
        }
    }

    /// Enter: makes or renames the item, unless the name is wrong or the same.
    pub(super) fn accept_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.validate_edit(cx);
        let Some(edit) = &self.edit else { return };
        if edit
            .message
            .as_ref()
            .is_some_and(|message| message.severity == Severity::Error)
        {
            return;
        }
        let Some(edit) = self.edit.take() else { return };
        let typed = edit.field.read(cx).text();
        let name = names::well_formed(&typed).to_owned();
        window.focus(&self.focus, cx);
        cx.notify();
        if name == edit.original() {
            return;
        }
        self.make(edit.kind.clone(), edit.parent.clone(), name, window, cx);
    }

    /// Makes or renames the item: also the Retry of its error.
    fn make(
        &mut self,
        kind: EditKind,
        parent: PathBuf,
        name: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let target = parent.join(&name);
        // The folders a name with slashes makes, and the item.
        let mut made = Vec::new();
        let mut path = parent.clone();
        for part in name.split(['/', '\\']).filter(|part| !part.is_empty()) {
            path.push(part);
            made.push(path.clone());
        }
        let backend = self.backend.clone();
        let work = {
            let target = target.clone();
            let kind = kind.clone();
            cx.background_spawn(async move {
                match &kind {
                    EditKind::NewFolder => backend.create_folder(&target).await,
                    EditKind::NewFile => {
                        let options = WriteOptions {
                            expected: Expected::Missing,
                            unlock: false,
                        };
                        backend
                            .write(&target, Vec::new(), options)
                            .await
                            .map(|_| ())
                    }
                    EditKind::Rename(from) => backend.rename(from, &target, false).await,
                }
            })
        };
        cx.spawn_in(window, async move |explorer, cx| {
            let done = work.await;
            let _ = explorer.update_in(cx, |explorer, window, cx| match done {
                Ok(()) => {
                    explorer.record_edit(&kind, &name, &target);
                    explorer.edit_done(&kind, &made, &target, cx);
                }
                Err(err) => explorer.edit_failed(kind, parent, name, &err, window, cx),
            });
        })
        .detach();
    }

    /// What takes the edit back: `createBulkEdit` and `renameBulkEdit`.
    fn record_edit(&mut self, kind: &EditKind, name: &str, target: &Path) {
        match kind {
            EditKind::NewFile | EditKind::NewFolder => self.record(
                format!("Create {name}"),
                undo::Kind::Create,
                vec![undo::FileOp::Remove {
                    path: target.to_owned(),
                    folder: *kind == EditKind::NewFolder,
                }],
            ),
            EditKind::Rename(from) => {
                let old = from.file_name().unwrap_or_default().to_string_lossy();
                self.record(
                    format!("Rename {old} to {name}"),
                    undo::Kind::Move,
                    vec![undo::FileOp::Move {
                        from: target.to_owned(),
                        to: from.clone(),
                    }],
                );
            }
        }
    }

    /// The item was made or renamed: it shows, selected, and a new file opens.
    fn edit_done(
        &mut self,
        kind: &EditKind,
        made: &[PathBuf],
        target: &Path,
        cx: &mut Context<Self>,
    ) {
        let mut changes: Vec<FileChange> = made
            .iter()
            .map(|path| FileChange {
                path: path.clone(),
                kind: ChangeKind::Added,
            })
            .collect();
        if let EditKind::Rename(from) = kind {
            if let Some(tree) = &mut self.tree {
                tree.moved(from, target);
            }
            changes.insert(
                0,
                FileChange {
                    path: from.clone(),
                    kind: ChangeKind::Deleted,
                },
            );
            cx.emit(ExplorerEvent::Moved {
                from: from.clone(),
                to: target.to_owned(),
            });
        }
        self.list_changed(&changes, cx);
        if let Some(tree) = &mut self.tree {
            tree.reveal(target);
        }
        self.list_wanted(cx);
        self.selection.set(target);
        self.pending_reveal = Some(target.to_owned());
        if *kind == EditKind::NewFile {
            cx.emit(ExplorerEvent::OpenFile {
                path: target.to_owned(),
                focus_editor: true,
            });
        }
        cx.notify();
    }

    /// Says why the item could not be made or renamed: an error notification, with Retry for an
    /// item to make (`onErrorWithRetry`).
    fn edit_failed(
        &mut self,
        kind: EditKind,
        parent: PathBuf,
        name: String,
        err: &FileError,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let shown = parent.join(&name);
        let shown = shown.file_name().unwrap_or_default().to_string_lossy();
        let message = match kind {
            EditKind::NewFile => format!("Unable to create file '{shown}'. {err}"),
            EditKind::NewFolder => format!("Unable to create folder '{shown}'. {err}"),
            EditKind::Rename(_) => format!("Unable to rename to '{shown}'. {err}"),
        };
        let mut notification = notifications::error(message);
        if !matches!(kind, EditKind::Rename(_)) {
            let retry = Action::new("retry", "Retry", move |shell, window, cx| {
                let (kind, parent, name) = (kind.clone(), parent.clone(), name.clone());
                shell.explorer.update(cx, |explorer, cx| {
                    explorer.make(kind, parent, name, window, cx)
                });
            });
            notification = notification.with_actions(Actions {
                primary: vec![retry],
                secondary: Vec::new(),
            });
        }
        notifications::show_in(notification, window, cx);
    }
}

/// What is wrong with the name, under the box.
pub fn message_box(message: &Message, colors: &Colors) -> impl IntoElement {
    let (bg, border) = match message.severity {
        Severity::Error => (colors.input_error_bg, colors.input_error_border),
        Severity::Warning => (colors.input_warning_bg, colors.input_warning_border),
    };
    // `**name**` is bold.
    let mut text = String::new();
    let mut bold = Vec::new();
    for (index, part) in message.text.split("**").enumerate() {
        let start = text.len();
        text.push_str(part);
        if index % 2 == 1 {
            let style = HighlightStyle {
                font_weight: Some(FontWeight::BOLD),
                ..HighlightStyle::default()
            };
            bold.push((start..text.len(), style));
        }
    }
    div()
        .debug_selector(|| "explorer-name-message".into())
        .w_full()
        .p(px(MESSAGE_PADDING))
        .text_size(px(MESSAGE_FONT))
        .line_height(px(MESSAGE_LINE))
        .bg(rgba(bg))
        .border_1()
        .border_color(rgba(border))
        .child(StyledText::new(text).with_highlights(bold))
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;
    use std::sync::Arc;

    use gpui::{Entity, TestAppContext, VisualTestContext, px, size};

    use crate::keymap;
    use crate::notifications::model::Severity;
    use crate::notifications::testing::{Listed, listed, press};
    use crate::shell::Shell;

    /// A window whose explorer shows a folder with `src/lib.rs` in it.
    fn start(
        cx: &mut TestAppContext,
    ) -> (tempfile::TempDir, Entity<Shell>, &mut VisualTestContext) {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("src")).unwrap();
        fs::write(dir.path().join("src").join("lib.rs"), "").unwrap();
        cx.update(keymap::install);
        let (shell, cx) = cx.add_window_view(|window, cx| {
            Shell::new(Arc::new(backend::LocalBackend), None, window, cx)
        });
        cx.simulate_resize(size(px(1200.0), px(800.0)));
        let root = dir.path().to_owned();
        shell.update(cx, |shell, cx| {
            shell.explorer.update(cx, |explorer, cx| {
                explorer.set_root(Some(root), &[], 0.0, cx)
            });
        });
        cx.run_until_parked();
        (dir, shell, cx)
    }

    fn run(shell: &Entity<Shell>, id: &str, cx: &mut VisualTestContext) {
        cx.update(|window, cx| {
            shell.update(cx, |shell, cx| {
                shell
                    .explorer
                    .update(cx, |explorer, cx| explorer.run(id, window, cx))
            })
        });
        cx.run_until_parked();
    }

    fn select(shell: &Entity<Shell>, path: &Path, cx: &mut VisualTestContext) {
        shell.update(cx, |shell, cx| {
            shell.explorer.update(cx, |explorer, cx| {
                explorer.reveal_file(path, cx);
                explorer.selection.set(path);
            });
        });
        cx.run_until_parked();
    }

    #[gpui::test]
    fn a_file_that_cannot_be_made_is_an_error_with_retry(cx: &mut TestAppContext) {
        let (dir, shell, cx) = start(cx);
        let src = dir.path().join("src");
        select(&shell, &src, cx);
        run(&shell, "explorer.newFile", cx);
        cx.simulate_input("new.txt");
        // Another program makes it meanwhile.
        fs::write(src.join("new.txt"), "theirs").unwrap();
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert!(!cx.has_pending_prompt());
        let error = listed(&shell, cx).remove(0);
        assert_eq!(error.severity, Severity::Error);
        assert!(
            error
                .message
                .starts_with("Unable to create file 'new.txt'."),
            "{}",
            error.message
        );
        assert_eq!(error.buttons, ["Retry"]);
        fs::remove_file(src.join("new.txt")).unwrap();
        press(&shell, "Retry", cx);
        assert_eq!(fs::read(src.join("new.txt")).unwrap(), b"");
        assert_eq!(listed(&shell, cx), []);
    }

    #[gpui::test]
    fn a_rename_that_fails_is_an_error(cx: &mut TestAppContext) {
        let (dir, shell, cx) = start(cx);
        let src = dir.path().join("src");
        select(&shell, &src, cx);
        run(&shell, "renameFile", cx);
        cx.simulate_keystrokes("ctrl-a");
        cx.simulate_input("main");
        // Another program takes it away meanwhile.
        fs::remove_dir_all(&src).unwrap();
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert!(!cx.has_pending_prompt());
        let listed = listed(&shell, cx);
        assert_eq!(listed.len(), 1);
        assert!(
            listed[0].message.starts_with("Unable to rename to 'main'."),
            "{:?}",
            listed[0]
        );
        assert_eq!(
            listed[0],
            Listed {
                buttons: Vec::new(),
                ..listed[0].clone()
            }
        );
    }

    #[gpui::test]
    fn pasting_a_folder_into_itself_is_an_error(cx: &mut TestAppContext) {
        let (dir, shell, cx) = start(cx);
        let inner = dir.path().join("src").join("inner");
        fs::create_dir(&inner).unwrap();
        cx.run_until_parked();
        select(&shell, &dir.path().join("src"), cx);
        run(&shell, "filesExplorer.copy", cx);
        select(&shell, &inner, cx);
        run(&shell, "filesExplorer.paste", cx);
        assert!(!cx.has_pending_prompt());
        assert_eq!(
            listed(&shell, cx),
            [Listed {
                severity: Severity::Error,
                message: "File to paste is an ancestor of the destination folder".to_owned(),
                buttons: Vec::new(),
            }]
        );
    }
}
