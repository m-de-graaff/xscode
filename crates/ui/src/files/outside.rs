//! The open file changed by another program, as VS Code 1.150.0's `textFileEditorModel.ts`
//! (`onDidFilesChange`, `setOrphaned`) and `textFileEditorModelManager.ts` (`onDidFilesChange`,
//! which reloads models without unsaved changes). A file without unsaved changes is read again,
//! as an edit that can be undone; one with them keeps them, and saving says the file changed. A
//! file deleted, once 100 ms later it is still gone, stays open with its tab struck through, and
//! saving makes it again.

use std::path::{Path, PathBuf};
use std::time::Duration;

use backend::{ChangeKind, Expected, FileChange, FileError, FileStat, relative};
use gpui::{AppContext, AsyncWindowContext, Context, WeakEntity, Window};

use crate::editors::part::DocId;
use crate::notifications;
use crate::shell::Shell;
use crate::user_files::edit_between;

/// VS Code waits this long before it takes a delete for real: an editor saving a file can delete
/// it and make it again.
const DELETE_CHECK: Duration = Duration::from_millis(100);

impl Shell {
    /// Other programs changed files: the open ones are read again or marked deleted.
    pub(crate) fn open_file_changed(
        &mut self,
        changes: &[FileChange],
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let paths: Vec<PathBuf> = self
            .documents
            .iter()
            .filter_map(|doc| doc.path.clone())
            .collect();
        for path in paths {
            // A change to the file, or to a folder it is in, as a folder deleted or rescanned.
            let touched = changes
                .iter()
                .filter(|change| relative(&change.path, &path).is_some())
                .map(|change| change.kind)
                .next_back();
            let Some(kind) = touched else { continue };
            self.start(window, cx, async move |shell, cx| {
                if kind == ChangeKind::Deleted {
                    cx.background_executor().timer(DELETE_CHECK).await;
                }
                check(&shell, path, cx).await;
            });
        }
    }
}

/// Looks at the file now: deleted, changed, or as it was.
async fn check(shell: &WeakEntity<Shell>, path: PathBuf, cx: &mut AsyncWindowContext) {
    let stat = shell.read_with(cx, |shell, _| shell.backend.stat(&path));
    let Ok(stat) = stat else { return };
    let stat = cx.background_spawn(stat).await;
    let open = |shell: &Shell| shell.doc_by_path(&path);
    match stat {
        Err(FileError::NotFound) => {
            let _ = shell.update_in(cx, |shell, window, cx| {
                let Some(doc) = open(shell).and_then(|id| shell.doc_mut(id)) else {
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
                let doc = shell.doc(open(shell)?)?;
                let known = matches!(doc.on_disk, Expected::Same(known)
                    if known.modified == stat.modified && known.size == stat.size);
                Some((known && !doc.deleted, doc.is_dirty(cx), doc.has_text()))
            });
            let Ok(Some((same, dirty, has_text))) = same else {
                return;
            };
            if same {
                return;
            }
            if dirty || !has_text {
                // The changes stay; saving says that the file changed. It is there again. An
                // image reads itself (`Shell::images_changed`).
                let _ = shell.update(cx, |shell, cx| {
                    if let Some(doc) = open(shell).and_then(|id| shell.doc_mut(id)) {
                        doc.deleted = false;
                        if !has_text {
                            doc.on_disk = Expected::Same(FileStat {
                                modified: stat.modified,
                                size: stat.size,
                            });
                        }
                    }
                    cx.notify();
                });
                return;
            }
            reload(shell, &path, cx).await;
        }
    }
}

/// `workbench.files.action.revertModel`: reads the file again into the editor, unsaved changes
/// or not. A file that cannot be read leaves them, and says so.
pub(super) async fn revert(shell: &WeakEntity<Shell>, id: DocId, cx: &mut AsyncWindowContext) {
    let path = shell.read_with(cx, |shell, _| shell.doc(id)?.path.clone());
    if let Ok(Some(path)) = path
        && let Err(error) = read_again(shell, &path, true, cx).await
    {
        let message = format!("Failed to revert '{}': {error}", super::name(&path));
        notifications::show(notifications::error(message), cx);
    }
}

/// Reads the file again into the editor, which has no unsaved changes, as one edit.
async fn reload(shell: &WeakEntity<Shell>, path: &Path, cx: &mut AsyncWindowContext) {
    // One that cannot be read now stays as it is.
    let _ = read_again(shell, path, false, cx).await;
}

/// Reads the file again into the editor as one edit: unless `revert`, only while it has no unsaved
/// changes.
async fn read_again(
    shell: &WeakEntity<Shell>,
    path: &Path,
    revert: bool,
    cx: &mut AsyncWindowContext,
) -> Result<(), FileError> {
    let start = shell.read_with(cx, |shell, _| {
        let doc = shell
            .doc(shell.doc_by_path(path)?)
            .filter(|doc| doc.has_text())?;
        Some((shell.backend.read(path), doc.encoding))
    });
    let Ok(Some((read, encoding))) = start else {
        return Ok(());
    };
    let content = cx.background_spawn(read).await?;
    let decoded = encoding::decode_as(&content.bytes, encoding);
    let _ = shell.update_in(cx, |shell, window, cx| {
        let Some(doc) = shell.doc_by_path(path).and_then(|id| shell.doc_mut(id)) else {
            return;
        };
        // Typed into meanwhile.
        if !revert && doc.is_dirty(cx) {
            return;
        }
        // The file's line breaks are the buffer's: only the text is compared.
        let eol = doc.view.read(cx).editor.buffer().eol();
        let mut new = buffer::TextBuffer::exact(&decoded.text, eol).text();
        // A Search editor shows its results, and its settings in its inputs.
        if let Some(search) = &mut doc.search
            && let Ok((config, body)) = crate::search_editor::parse_serialized(&new)
        {
            new = body;
            if revert {
                search.query = config.query.clone();
                search
                    .view
                    .update(cx, |view, cx| view.apply_config(&config, cx));
            }
        }
        doc.view.update(cx, |view, cx| {
            let old = view.editor.buffer().text();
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
        let id = doc.id;
        shell.close_save_error(id, cx);
        shell.update_title(window, cx);
        cx.notify();
    });
    Ok(())
}
