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
    AppContext, Context, Entity, Focusable, FontWeight, HighlightStyle, PromptLevel, StyledText,
    Subscription, Window, div, prelude::*, px, rgba,
};

use super::names::{self, Message, Severity};
use super::{Explorer, ExplorerEvent, IGNORE_CASE, undo};
use crate::colors::Colors;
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
        let exists =
            |name: &str| tree.is_some_and(|tree| tree.has_child(&edit.parent, name, IGNORE_CASE));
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
        let target = edit.parent.join(&name);
        // The folders a name with slashes makes, and the item.
        let mut made = Vec::new();
        let mut path = edit.parent.clone();
        for part in name.split(['/', '\\']).filter(|part| !part.is_empty()) {
            path.push(part);
            made.push(path.clone());
        }
        let backend = self.backend.clone();
        let kind = edit.kind.clone();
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
                Err(err) => explorer.edit_failed(&kind, &target, &err, window, cx),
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

    /// Says why the item could not be made or renamed.
    fn edit_failed(
        &mut self,
        kind: &EditKind,
        target: &Path,
        err: &FileError,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let name = target.file_name().unwrap_or_default().to_string_lossy();
        let message = match kind {
            EditKind::NewFile => format!("Unable to create file '{name}'."),
            EditKind::NewFolder => format!("Unable to create folder '{name}'."),
            EditKind::Rename(_) => format!("Unable to rename to '{name}'."),
        };
        let detail = err.to_string();
        let answer = window.prompt(PromptLevel::Critical, &message, Some(&detail), &["OK"], cx);
        cx.spawn(async move |_, _| {
            let _ = answer.await;
        })
        .detach();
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
