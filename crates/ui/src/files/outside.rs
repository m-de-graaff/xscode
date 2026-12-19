//! The open file changed by another program, as VS Code 1.150.0's `textFileEditorModel.ts`
//! (`onDidFilesChange`, `setOrphaned`) and `textFileEditorModelManager.ts` (`onDidFilesChange`,
//! which reloads models without unsaved changes). A file without unsaved changes is read again,
//! as an edit that can be undone; one with them keeps them, and saving says the file changed. A
//! file deleted, once 100 ms later it is still gone, stays open with its tab struck through, and
//! saving makes it again.

use std::path::{Path, PathBuf};
use std::time::Duration;

use backend::{ChangeKind, Expected, FileChange, FileError, relative};
use gpui::{AppContext, AsyncWindowContext, Context, WeakEntity, Window};

use crate::shell::Shell;
use crate::user_files::edit_between;

/// VS Code waits this long before it takes a delete for real: an editor saving a file can delete
/// it and make it again.
const DELETE_CHECK: Duration = Duration::from_millis(100);

impl Shell {
    /// Other programs changed files: the open file is read again or marked deleted.
    pub(crate) fn open_file_changed(
        &mut self,
        changes: &[FileChange],
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let Some(path) = self.document.as_ref().and_then(|doc| doc.path.clone()) else {
            return;
        };
        // A change to the file, or to a folder it is in, as a folder deleted or rescanned.
        let touched = changes
            .iter()
            .filter(|change| relative(&change.path, &path).is_some())
            .map(|change| change.kind)
            .next_back();
        let Some(kind) = touched else { return };
        self.start(window, cx, async move |shell, cx| {
            if kind == ChangeKind::Deleted {
                cx.background_executor().timer(DELETE_CHECK).await;
            }
            check(&shell, path, cx).await;
        });
    }
}

/// Looks at the file now: deleted, changed, or as it was.
async fn check(shell: &WeakEntity<Shell>, path: PathBuf, cx: &mut AsyncWindowContext) {
    let stat = shell.read_with(cx, |shell, _| shell.backend.stat(&path));
    let Ok(stat) = stat else { return };
    let stat = cx.background_spawn(stat).await;
    let still_open = |shell: &Shell| {
        shell
            .document
            .as_ref()
            .is_some_and(|doc| doc.path.as_deref() == Some(path.as_path()))
    };
    match stat {
        Err(FileError::NotFound) => {
            let _ = shell.update_in(cx, |shell, window, cx| {
                if !still_open(shell) {
                    return;
                }
                let Some(doc) = &mut shell.document else {
                    return;
                };
                if !doc.deleted {
                    doc.deleted = true;
                    // Saving makes the file again.
                    doc.on_disk = Expected::Missing;
                    shell.update_title(window, cx);
                    cx.notify();
                }
            });
        }
        Err(_) => {}
        Ok(stat) if stat.is_folder => {}
        Ok(stat) => {
            let same = shell.read_with(cx, |shell, cx| {
                let doc = shell.document.as_ref().filter(|_| still_open(shell))?;
                let known = matches!(doc.on_disk, Expected::Same(known)
                    if known.modified == stat.modified && known.size == stat.size);
                Some((known && !doc.deleted, doc.is_dirty(cx)))
            });
            let Ok(Some((same, dirty))) = same else {
                return;
            };
            if same {
                return;
            }
            if dirty {
                // The changes stay; saving says that the file changed. It is there again.
                let _ = shell.update(cx, |shell, cx| {
                    if let Some(doc) = &mut shell.document {
                        doc.deleted = false;
                    }
                    cx.notify();
                });
                return;
            }
            reload(shell, &path, cx).await;
        }
    }
}

/// Reads the file again into the editor, which has no unsaved changes, as one edit.
async fn reload(shell: &WeakEntity<Shell>, path: &Path, cx: &mut AsyncWindowContext) {
    let start = shell.read_with(cx, |shell, _| {
        let doc = shell.document.as_ref()?;
        Some((shell.backend.read(path), doc.encoding))
    });
    let Ok(Some((read, encoding))) = start else {
        return;
    };
    let Ok(content) = cx.background_spawn(read).await else {
        return;
    };
    let decoded = encoding::decode_as(&content.bytes, encoding);
    let _ = shell.update_in(cx, |shell, window, cx| {
        let Some(doc) = &mut shell.document else {
            return;
        };
        // Typed into, or another file, meanwhile.
        if doc.path.as_deref() != Some(path) || doc.is_dirty(cx) {
            return;
        }
        doc.view.update(cx, |view, cx| {
            let buffer = view.editor.buffer();
            let old = buffer.text();
            // The file's line breaks are the buffer's: only the text is compared.
            let new = buffer::TextBuffer::exact(&decoded.text, buffer.eol()).text();
            if old != new {
                let edit = edit_between(view.editor.buffer(), &old, &new);
                view.editor.push_undo_stop();
                view.editor.edit(&[edit]);
                view.editor.push_undo_stop();
                cx.notify();
            }
        });
        let version = doc.view.read(cx).editor.alternative_version();
        doc.saved_version = version;
        doc.seen_version = version;
        doc.on_disk = Expected::Same(content.stat);
        doc.exact = decoded.exact;
        doc.deleted = false;
        shell.update_title(window, cx);
        cx.notify();
    });
}
