//! Saving without being asked, and keeping a backup of unsaved text so that it survives the app.
//! Follows VS Code 1.150.0's `src/vs/workbench/browser/parts/editor/editorAutoSave.ts`,
//! `src/vs/workbench/services/workingCopy/common/workingCopyBackupTracker.ts` and its
//! `electron-browser` part, which backs up at exit.

use std::path::PathBuf;
use std::time::{Duration, UNIX_EPOCH};

use backend::{Expected, FileStat, WriteOptions};
use buffer::TextBuffer;
use encoding::Encoding;
use gpui::{AsyncWindowContext, Context, WeakEntity, Window, prelude::*};
use settings::{AutoSave, HotExit};
use state::{Backup, Backups, Meta, Resource};

use super::{Document, Loaded, ask, name, open, write};
use crate::editors::part::DocId;

#[cfg(test)]
mod tests;
use crate::shell::Shell;

/// `DEFAULT_BACKUP_SCHEDULE_DELAYS`: how long after the last change a backup is written.
pub const BACKUP_DELAY: Duration = Duration::from_millis(1000);
/// The same while files save themselves often, so the backup does not race the save.
pub const BACKUP_DELAY_LONG: Duration = Duration::from_millis(2000);

impl Document {
    /// What the backup of this text is of.
    pub(super) fn resource(&self) -> Resource {
        match &self.path {
            Some(path) => Resource::File(path.clone()),
            None => Resource::Untitled(self.untitled.clone()),
        }
    }

    /// What a backup keeps of the file: what it was like, and its encoding.
    fn meta(&self) -> Meta {
        if self.path.is_none() {
            return Meta::default();
        }
        let stat = match self.on_disk {
            Expected::Same(stat) => Some(stat),
            _ => None,
        };
        Meta {
            mtime: stat.and_then(|stat| {
                let since = stat.modified.duration_since(UNIX_EPOCH).ok()?;
                u64::try_from(since.as_millis()).ok()
            }),
            size: stat.map(|stat| stat.size),
            encoding: Some(self.encoding.id()),
            lossy: !self.exact,
            ..Meta::default()
        }
    }

    /// Untitled text, files whose bytes were not all valid text, and files whose last
    /// auto-save failed are not saved without being asked; nor, with
    /// `files.autoSaveWorkspaceFilesOnly`, files outside the folder.
    fn can_auto_save(&self, shell: &Shell) -> bool {
        self.exact
            && self.save_failed.is_none()
            && self
                .path
                .as_deref()
                .is_some_and(|path| shell.may_auto_save_at(path))
    }
}

impl Shell {
    /// Keeps backups in the user data folder. Only the app that has the folder's state file open
    /// does: two apps on one folder would overwrite each other's.
    pub fn keep_backups_in(&mut self, user_data_dir: &std::path::Path) {
        let workspace = self.workspace.as_ref().map(|workspace| &workspace.id);
        self.backups = Some(Backups::for_workspace(user_data_dir, workspace));
        self.user_data_dir = Some(user_data_dir.to_owned());
    }

    /// Whether unsaved text is kept when the window closes, without asking.
    pub(super) fn hot_exit(&self) -> bool {
        self.settings.files.hot_exit != HotExit::Off && self.backups.is_some()
    }

    /// Shows the newest backup, or the one of `file`. Without one, opens `file`, or else
    /// `reopen`, the file that was open in the folder, if it is still there.
    pub fn open_or_restore(
        &mut self,
        file: Option<PathBuf>,
        reopen: Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(backups) = self.backups.clone() else {
            if let Some(file) = file {
                self.open(file, window, cx);
            } else if let Some(file) = reopen {
                self.start(window, cx, async move |shell, cx| {
                    reopen_if_there(&shell, file, cx).await;
                });
            }
            return;
        };
        self.start(window, cx, async move |shell, cx| {
            let wanted = file.clone().map(Resource::File);
            let found = cx
                .background_spawn(async move {
                    match wanted {
                        Some(resource) => backups.read_of(&resource),
                        None => backups.list().into_iter().next(),
                    }
                })
                .await;
            match found {
                Some(backup) => {
                    // Fails only when the window is gone.
                    let _ = shell.update_in(cx, |shell, window, cx| {
                        shell.show_backup(backup, window, cx);
                    });
                }
                None => {
                    if let Some(file) = file {
                        open(&shell, file, true, cx).await;
                    } else if let Some(file) = reopen {
                        reopen_if_there(&shell, file, cx).await;
                    }
                }
            }
        });
    }

    /// Shows the text of a backup, unsaved. A file is not read: if it changed since, saving says
    /// so, as in VS Code.
    fn show_backup(&mut self, backup: Backup, window: &mut Window, cx: &mut Context<Self>) {
        let Backup {
            resource,
            meta,
            text,
        } = backup;
        let exact = !meta.lossy;
        let (path, encoding, on_disk) = match &resource {
            Resource::File(path) => {
                let encoding = meta.encoding.as_deref().and_then(Encoding::from_id);
                let on_disk = match (meta.mtime, meta.size) {
                    (Some(mtime), Some(size)) => Expected::Same(FileStat {
                        modified: UNIX_EPOCH + Duration::from_millis(mtime),
                        size,
                    }),
                    _ => Expected::Anything,
                };
                (
                    Some(path.clone()),
                    encoding.unwrap_or(Encoding::UTF8),
                    on_disk,
                )
            }
            Resource::Untitled(_) => (None, Encoding::UTF8, Expected::Missing),
        };
        let loaded = Loaded {
            buffer: TextBuffer::exact(&text, self.settings.eol),
            encoding,
            exact,
            on_disk,
        };
        let untitled = match &resource {
            Resource::Untitled(name) => Some(name.clone()),
            Resource::File(_) => None,
        };
        let view = self.show(path, loaded, window, cx);
        let version = view.read(cx).editor.alternative_version();
        if let Some(doc) = self.documents.last_mut() {
            if let Some(name) = untitled {
                doc.untitled = name;
            }
            // No version is the saved one: the text is not in the file.
            doc.saved_version = u64::MAX;
            doc.seen_version = version;
            doc.backed_up = Some((resource, version));
        }
        self.update_title(window, cx);
    }

    /// The editor changed: maybe its text. Starts the timers of auto-save and of the backup
    /// again, or stops them when the text is the saved one.
    pub(crate) fn text_changed(&mut self, id: DocId, window: &Window, cx: &mut Context<Self>) {
        let files = self.settings.files;
        let can_back_up = self.backups.is_some();
        let can_auto_save = self.doc(id).is_some_and(|doc| doc.can_auto_save(self));
        let Some(doc) = self.doc_mut(id) else {
            return;
        };
        if !doc.is_dirty(cx) {
            // Also when no backup was recorded: a write the next change dropped may have
            // finished.
            self.throw_away_backup(id, cx);
            return;
        }
        let version = doc.view.read(cx).editor.alternative_version();
        if version == doc.seen_version {
            return;
        }
        doc.seen_version = version;
        if files.auto_save == AutoSave::AfterDelay && can_auto_save {
            let delay = Duration::from_millis(files.auto_save_delay);
            doc.auto_save = Some(cx.spawn_in(window, async move |shell, cx| {
                cx.background_executor().timer(delay).await;
                let _ = shell.update_in(cx, |shell, window, cx| {
                    // Unless auto-save was turned off meanwhile.
                    if shell.settings.files.auto_save == AutoSave::AfterDelay {
                        shell.auto_save(id, window, cx);
                    }
                });
            }));
        }
        if can_back_up {
            let delay = if files.short_auto_save_delay() && doc.path.is_some() {
                BACKUP_DELAY_LONG
            } else {
                BACKUP_DELAY
            };
            doc.backup = Some(cx.spawn_in(window, async move |shell, cx| {
                cx.background_executor().timer(delay).await;
                if let Err(err) = back_up(&shell, id, cx).await {
                    eprintln!("could not back up the unsaved text: {err}");
                }
            }));
        }
    }

    /// The file was moved: unsaved text is backed up under its new name, and the backup under the
    /// old one goes.
    pub(crate) fn back_up_moved(&mut self, id: DocId, window: &Window, cx: &mut Context<Self>) {
        let can_back_up = self.backups.is_some();
        let Some(doc) = self.doc_mut(id) else {
            return;
        };
        if can_back_up && doc.is_dirty(cx) {
            doc.backup = Some(cx.spawn_in(window, async move |shell, cx| {
                if let Err(err) = back_up(&shell, id, cx).await {
                    eprintln!("could not back up the unsaved text: {err}");
                }
            }));
        }
    }

    /// The unsaved text is thrown away: stops the timers and deletes its backup.
    pub(crate) fn throw_away_backup(&mut self, id: DocId, cx: &mut Context<Self>) {
        let Some(doc) = self.doc_mut(id) else {
            return;
        };
        doc.auto_save = None;
        doc.backup = None;
        let resource = doc.resource();
        if let Some((old, _)) = doc.backed_up.take().filter(|(old, _)| *old != resource) {
            self.discard_backup(old, cx);
        }
        self.discard_backup(resource, cx);
    }

    /// Deletes a backup, and any write of it that started before.
    fn discard_backup(&self, resource: Resource, cx: &mut Context<Self>) {
        if let Some(backups) = self.backups.clone() {
            let ticket = backups.ticket();
            cx.background_spawn(async move {
                if let Err(err) = backups.discard_in_turn(ticket, &resource) {
                    eprintln!("could not delete the backup: {err}");
                }
            })
            .detach();
        }
    }

    /// Saves the file if it may be saved without being asked. Asks nothing, also when it fails.
    pub(crate) fn auto_save(&mut self, id: DocId, window: &Window, cx: &mut Context<Self>) {
        let wanted = self
            .doc(id)
            .is_some_and(|doc| doc.can_auto_save(self) && doc.is_dirty(cx));
        if wanted {
            self.start(window, cx, async move |shell, cx| {
                save_quietly(&shell, id, cx).await
            });
        }
    }

    /// Saves every file that may be saved without being asked.
    pub(crate) fn auto_save_all(&mut self, window: &Window, cx: &mut Context<Self>) {
        let ids: Vec<DocId> = self.documents.iter().map(|doc| doc.id).collect();
        for id in ids {
            self.auto_save(id, window, cx);
        }
    }

    /// The focus left an editor: `files.autoSave` `onFocusChange` saves its file.
    pub(super) fn focus_left_editor(&mut self, id: DocId, window: &Window, cx: &mut Context<Self>) {
        if self.settings.files.auto_save == AutoSave::OnFocusChange {
            self.auto_save(id, window, cx);
        }
    }

    /// The window lost the focus: `onFocusChange` and `onWindowChange` save.
    pub fn window_deactivated(&mut self, window: &Window, cx: &mut Context<Self>) {
        if matches!(
            self.settings.files.auto_save,
            AutoSave::OnFocusChange | AutoSave::OnWindowChange
        ) {
            self.auto_save_all(window, cx);
        }
    }

    /// Writes the backup now, waiting for it, when the app quits with the window open: Windows
    /// ends the session.
    pub fn back_up_now(&mut self, cx: &mut Context<Self>) {
        if self.closed || !self.hot_exit() {
            return;
        }
        let Some(backups) = &self.backups else {
            return;
        };
        for doc in &mut self.documents {
            let editor = &doc.view.read(cx).editor;
            let version = editor.alternative_version();
            let up_to_date = doc.backed_up.as_ref().map(|(_, version)| *version) == Some(version);
            if !doc.is_dirty(cx) || up_to_date {
                continue;
            }
            let resource = doc.resource();
            let ticket = backups.ticket();
            let chunks = editor.buffer().chunks();
            match backups.write_in_turn(ticket, &resource, &doc.meta(), chunks) {
                Ok(true) => doc.backed_up = Some((resource, version)),
                Ok(false) => {}
                Err(err) => eprintln!("could not back up the unsaved text: {err}"),
            }
        }
    }
}

/// Writes the backup of the text as it is now, unless the one there is of this version. A backup
/// of text that was saved meanwhile is deleted again.
async fn back_up(
    shell: &WeakEntity<Shell>,
    id: DocId,
    cx: &mut AsyncWindowContext,
) -> std::io::Result<()> {
    let job = shell.read_with(cx, |shell, cx| {
        let backups = shell.backups.clone()?;
        let doc = shell.doc(id)?;
        let editor = &doc.view.read(cx).editor;
        let version = editor.alternative_version();
        let up_to_date = doc.backed_up.as_ref().map(|(_, version)| *version) == Some(version);
        if !doc.is_dirty(cx) || up_to_date {
            return None;
        }
        Some((
            backups.ticket(),
            backups,
            doc.resource(),
            doc.meta(),
            editor.buffer().clone(),
            version,
        ))
    });
    let Ok(Some((ticket, backups, resource, meta, buffer, version))) = job else {
        return Ok(());
    };
    let written = resource.clone();
    let keep = backups.clone();
    let wrote = cx
        .background_spawn(
            async move { keep.write_in_turn(ticket, &written, &meta, buffer.chunks()) },
        )
        .await?;
    // A later write or delete came first: this text is old.
    if !wrote {
        return Ok(());
    }
    let stale = shell.update(cx, |shell, cx| {
        // The window or the file is gone: the backup stays.
        let doc = shell.doc_mut(id)?;
        // Saved or saved under another name meanwhile: this backup is of nothing now.
        if !doc.is_dirty(cx) || doc.resource() != resource {
            return Some(resource);
        }
        let before = doc.backed_up.replace((resource.clone(), version));
        before.map(|(old, _)| old).filter(|old| *old != resource)
    });
    if let Ok(Some(stale)) = stale {
        backups.discard(&stale)?;
    }
    Ok(())
}

/// Saves the file without asking anything. When that fails, the file is not saved without being
/// asked again until a save the user asked for works: VS Code's error mode.
async fn save_quietly(shell: &WeakEntity<Shell>, id: DocId, cx: &mut AsyncWindowContext) {
    let start = shell.read_with(cx, |shell, cx| {
        let doc = shell.doc(id)?;
        if !doc.can_auto_save(shell) || !doc.is_dirty(cx) {
            return None;
        }
        Some((doc.path.clone()?, doc.on_disk, doc.encoding))
    });
    let Ok(Some((path, on_disk, encoding))) = start else {
        return;
    };
    let options = WriteOptions {
        expected: on_disk,
        unlock: false,
    };
    if let Some(Err(error)) = write(shell, id, &path, encoding, options, cx).await {
        let message = format!("Failed to save '{}': {}", name(&path), error.message());
        let _ = shell.update(cx, |shell, cx| {
            if let Some(doc) = shell.doc_mut(id) {
                doc.save_failed = Some(message);
            }
            cx.notify();
        });
    }
}

/// Opens the file that was open in the folder, unless it is gone.
async fn reopen_if_there(shell: &WeakEntity<Shell>, file: PathBuf, cx: &mut AsyncWindowContext) {
    let Ok(stat) = shell.read_with(cx, |shell, _| shell.backend.stat(&file)) else {
        return;
    };
    if cx
        .background_spawn(stat)
        .await
        .is_ok_and(|stat| !stat.is_folder)
    {
        open(shell, file, false, cx).await;
    }
}

/// Before the window closes with unsaved text: saves what may be saved without asking, then
/// backs up the rest. Returns whether the window may close.
pub(crate) async fn back_up_for_exit(
    shell: &WeakEntity<Shell>,
    cx: &mut AsyncWindowContext,
) -> bool {
    let ids = shell.read_with(cx, |shell, _| {
        let ids: Vec<DocId> = shell.documents.iter().map(|doc| doc.id).collect();
        (shell.settings.files.auto_save, ids)
    });
    let Ok((auto_save, ids)) = ids else {
        return true;
    };
    if auto_save != AutoSave::Off {
        for id in &ids {
            save_quietly(shell, *id, cx).await;
        }
    }
    let mut failed = Vec::new();
    let mut last_error = None;
    for id in ids {
        if let Err(err) = back_up(shell, id, cx).await {
            let name = shell.read_with(cx, |shell, _| shell.doc(id).map(Document::name));
            failed.push(name.ok().flatten().unwrap_or_default());
            last_error = Some(err);
        }
    }
    let Some(err) = last_error else {
        return true;
    };
    let message =
        "The following editors with unsaved changes could not be saved to the backup location.";
    let detail = format!(
        "{}\nTry saving or reverting the editors with unsaved changes first and then try \
         again.\n\n{err}",
        failed.join("\n")
    );
    // "OK" last: closing the question keeps the window, as VS Code's.
    ask(cx, message, Some(&detail), &["Quit Anyway", "OK"]).await == 0
}
