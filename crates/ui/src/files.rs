//! Opening and saving files, and the questions about them. Follows VS Code 1.150.0's
//! `src/vs/workbench/services/textfile/common/textFileEditorModel.ts`, the messages of
//! `src/vs/workbench/contrib/files/browser/editors/textFileSaveErrorHandler.ts` and
//! `src/vs/workbench/services/dialogs/browser/abstractFileDialogService.ts`.

pub(crate) mod auto_save;
mod encoding_picker;
mod language_picker;
mod outside;
#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};

use backend::{Expected, FileError, WriteOptions};
use buffer::{Eol, TextBuffer};
use encoding::{Encoding, Unmappable};
use gpui::{
    App, AsyncWindowContext, Context, Entity, Focusable, PathPromptOptions, PromptLevel,
    Subscription, Task, WeakEntity, Window, prelude::*,
};
use state::Resource;
use syntax::Language;

use crate::WINDOW_TITLE;
use crate::editor_view::EditorView;
use crate::file_icons;
use crate::shell::Shell;

/// VS Code's name for a file that was never saved.
const UNTITLED: &str = "Untitled-1";

/// The longest first line that tells the language of a file.
const FIRST_LINE_CHARS: usize = 1000;

/// The file in the editor area.
pub struct Document {
    pub view: Entity<EditorView>,
    /// `None` for a new file without a name.
    pub path: Option<PathBuf>,
    /// The language VS Code gives it for icons, from its name and first line when it was shown.
    pub language_id: &'static str,
    encoding: Encoding,
    /// Saving keeps every byte that was not edited. False when some were not valid text.
    exact: bool,
    /// The file as last read or written. `Anything` after a write that failed halfway: the file can
    /// then have any content, so the text has to be saved again.
    on_disk: Expected,
    /// Another program deleted the file: its tab is struck through until it is saved again.
    pub deleted: bool,
    /// `Editor::alternative_version` when the text was the same as the file.
    saved_version: u64,
    /// Why the last save without asking failed: no more of them until a save the user asked for
    /// works. VS Code's error mode. The status bar shows it.
    save_failed: Option<String>,
    /// What the backup is of, and the version it has.
    backed_up: Option<(Resource, u64)>,
    /// The version the timers of auto-save and of the backup were started for.
    seen_version: u64,
    auto_save: Option<Task<()>>,
    backup: Option<Task<()>>,
    _changes: Subscription,
    _focus_out: Subscription,
}

/// The text of a file, ready to show.
struct Loaded {
    buffer: TextBuffer,
    encoding: Encoding,
    exact: bool,
    on_disk: Expected,
}

impl Loaded {
    /// Text that is in no file. `eol` is for text without line breaks.
    fn new(text: &str, eol: Eol) -> Self {
        Self {
            buffer: TextBuffer::exact(text, eol),
            encoding: Encoding::UTF8,
            exact: true,
            on_disk: Expected::Missing,
        }
    }
}

/// Why a file was not saved.
enum SaveError {
    File(FileError),
    Encoding(Unmappable),
}

impl SaveError {
    fn message(&self) -> String {
        match self {
            SaveError::File(error) => error.to_string(),
            SaveError::Encoding(error) => format!("{error}."),
        }
    }
}

impl Document {
    /// Why the last save without asking failed, as VS Code's notification says it.
    pub fn save_failure(&self) -> Option<&str> {
        self.save_failed.as_deref()
    }

    pub fn encoding(&self) -> Encoding {
        self.encoding
    }

    pub fn is_dirty(&self, cx: &App) -> bool {
        self.on_disk == Expected::Anything
            || self.view.read(cx).editor.alternative_version() != self.saved_version
    }

    pub fn name(&self) -> String {
        self.path.as_deref().map_or(UNTITLED.into(), name)
    }

    /// The path, or for a file that was never saved its name.
    pub fn path_or_name(&self) -> PathBuf {
        self.path.clone().unwrap_or_else(|| PathBuf::from(UNTITLED))
    }
}

fn name(path: &Path) -> String {
    let name = path.file_name().unwrap_or(path.as_os_str());
    name.to_string_lossy().into_owned()
}

/// Asks a question. Returns the button, or the last one when the question was closed.
pub async fn ask(
    cx: &mut AsyncWindowContext,
    message: &str,
    detail: Option<&str>,
    buttons: &[&str],
) -> usize {
    cx.prompt(PromptLevel::Warning, message, detail, buttons)
        .await
        .unwrap_or(buttons.len() - 1)
}

impl Shell {
    /// `workbench.action.files.newUntitledFile`
    pub fn new_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.start(window, cx, async |shell, cx| {
            if may_discard(&shell, cx).await {
                // Fails only when the window is gone.
                let _ = shell.update_in(cx, |shell, window, cx| {
                    shell.show_text("", window, cx);
                });
            }
        });
    }

    /// `workbench.action.files.openFile`
    pub fn choose_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let chosen = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: None,
        });
        self.start(window, cx, async |shell, cx| {
            if let Ok(Ok(Some(paths))) = chosen.await
                && let Some(path) = paths.into_iter().next()
            {
                open(&shell, path, false, cx).await;
            }
        });
    }

    /// `workbench.action.files.save`
    pub fn save_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.start(window, cx, async |shell, cx| {
            save(&shell, false, cx).await;
        });
    }

    /// `workbench.action.files.saveAs`
    pub fn save_file_as(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.start(window, cx, async |shell, cx| {
            save(&shell, true, cx).await;
        });
    }

    /// `workbench.action.closeWindow`
    pub fn close_window(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.may_close(window, cx) {
            self.save_placement(window, cx);
            window.remove_window();
        }
    }

    /// The explorer moved or renamed the open file, or a folder it is in: the editor follows it,
    /// with the language of its new name, and its unsaved text is backed up under that name.
    /// The explorer deleted files: the open file, if one of them, is closed with its unsaved
    /// text, as VS Code always does for a delete made in the application.
    pub fn files_deleted(
        &mut self,
        paths: &[PathBuf],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let open = self.document.as_ref().and_then(|doc| doc.path.clone());
        let Some(open) = open else { return };
        if !paths
            .iter()
            .any(|path| backend::relative(path, &open).is_some())
        {
            return;
        }
        self.throw_away_backup(cx);
        self.document = None;
        self.update_title(window, cx);
        self.explorer
            .update(cx, |explorer, cx| explorer.show_file(None, cx));
        cx.notify();
    }

    pub fn file_moved(
        &mut self,
        from: &Path,
        to: &Path,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(doc) = &mut self.document else {
            return;
        };
        let Some(rest) = doc
            .path
            .as_deref()
            .and_then(|path| backend::relative(from, path))
        else {
            return;
        };
        let path = if rest.as_os_str().is_empty() {
            to.to_owned()
        } else {
            to.join(rest)
        };
        let language = Language::for_path(&path);
        doc.language_id = language_id(Some(&path), doc.view.read(cx).editor.buffer());
        doc.path = Some(path.clone());
        doc.view
            .update(cx, |view, cx| view.set_language(language, cx));
        self.update_title(window, cx);
        self.explorer
            .update(cx, |explorer, cx| explorer.show_file(Some(&path), cx));
        self.back_up_moved(window, cx);
    }

    /// Opens a file chosen in the explorer. A click leaves the keyboard in the explorer, as VS
    /// Code's preview does; Enter gives it to the editor.
    pub fn open_from_explorer(
        &mut self,
        path: PathBuf,
        focus_editor: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(doc) = &self.document
            && doc.path.as_ref() == Some(&path)
        {
            if focus_editor {
                let focus = doc.view.focus_handle(cx);
                window.focus(&focus, cx);
            }
            return;
        }
        self.editor_takes_focus = focus_editor;
        self.start(window, cx, async |shell, cx| {
            open(&shell, path, false, cx).await;
            let _ = shell.update(cx, |shell, _| shell.editor_takes_focus = true);
        });
    }

    /// Shows the file from the command line. It can be one that does not exist yet.
    pub fn open(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        self.start(window, cx, async |shell, cx| {
            open(&shell, path, true, cx).await;
        });
    }

    /// Shows text that is in no file.
    pub fn show_text(
        &mut self,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<EditorView> {
        let loaded = Loaded::new(text, self.settings.eol);
        self.show(None, loaded, window, cx)
    }

    /// Whether the window may close now. If not, it closes later, when the running saves are done
    /// and the question about unsaved changes is answered.
    /// With `files.hotExit`, unsaved text is backed up instead: closing the only window quits the
    /// app, and VS Code then keeps a backup of all unsaved text.
    pub fn may_close(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let dirty = self.document.as_ref().is_some_and(|doc| doc.is_dirty(cx));
        if !dirty && self.running == 0 {
            self.closed = true;
            return true;
        }
        if !self.closing {
            self.closing = true;
            let hot_exit = self.hot_exit();
            self.start(window, cx, async move |shell, cx| {
                let close = if hot_exit {
                    auto_save::back_up_for_exit(&shell, cx).await
                } else {
                    may_discard(&shell, cx).await
                };
                let _ = shell.update_in(cx, |shell, window, cx| {
                    shell.closing = false;
                    if close {
                        shell.closed = true;
                        shell.save_placement(window, cx);
                        window.remove_window();
                    }
                });
            });
        }
        false
    }

    /// Starts something that takes a while, after everything that was started before it. So two
    /// saves never write at the same time, and a window that closes waits for both.
    pub fn start(
        &mut self,
        window: &Window,
        cx: &Context<Self>,
        work: impl AsyncFnOnce(WeakEntity<Self>, &mut AsyncWindowContext) + 'static,
    ) {
        let before = self.last_work.take();
        self.running += 1;
        self.last_work = Some(cx.spawn_in(window, async move |shell, cx| {
            if let Some(before) = before {
                before.await;
            }
            work(shell.clone(), cx).await;
            let _ = shell.update(cx, |shell, _| shell.running -= 1);
        }));
    }

    fn show(
        &mut self,
        path: Option<PathBuf>,
        loaded: Loaded,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<EditorView> {
        // The options of the editor that goes stay with the folder.
        self.keep_find_options(cx);
        let options = self.settings.editor.clone();
        let language = path.as_deref().and_then(Language::for_path);
        let language_id = language_id(path.as_deref(), &loaded.buffer);
        let view = cx.new(|cx| {
            let mut view = EditorView::new(loaded.buffer, options, cx);
            view.set_language(language, cx);
            view
        });
        self.apply_find_options(&view, cx);
        let focus = view.focus_handle(cx);
        if std::mem::replace(&mut self.editor_takes_focus, true) {
            window.focus(&focus, cx);
        }
        let version = view.read(cx).editor.alternative_version();
        // The backup of the text that was shown before stays, as VS Code keeps the backups of
        // editors it did not restore.
        self.document = Some(Document {
            path,
            language_id,
            encoding: loaded.encoding,
            exact: loaded.exact,
            on_disk: loaded.on_disk,
            deleted: false,
            saved_version: version,
            save_failed: None,
            backed_up: None,
            seen_version: version,
            auto_save: None,
            backup: None,
            _changes: cx.observe_in(&view, window, |shell, _, window, cx| {
                shell.update_title(window, cx);
                shell.text_changed(window, cx);
            }),
            _focus_out: cx.on_focus_out(&focus, window, |shell, _, window, cx| {
                shell.focus_left_editor(window, cx);
            }),
            view: view.clone(),
        });
        self.update_title(window, cx);
        let shown = self.document.as_ref().and_then(|doc| doc.path.clone());
        self.explorer
            .update(cx, |explorer, cx| explorer.show_file(shown.as_deref(), cx));
        cx.notify();
        view
    }

    /// The editor calls this for every change, and for every blink of the cursor. VS Code's
    /// `window.title`: `${dirty}${activeEditorShort}${separator}${rootName}${separator}${appName}`.
    pub(crate) fn update_title(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut parts = Vec::new();
        if let Some(doc) = &self.document {
            let dirty = if doc.is_dirty(cx) { "\u{25cf} " } else { "" };
            parts.push(format!("{dirty}{}", doc.name()));
        }
        if let Some(workspace) = &self.workspace {
            parts.push(workspace.name());
        }
        parts.push(WINDOW_TITLE.into());
        let title = parts.join(" - ");
        let unsaved = self
            .document
            .as_ref()
            .filter(|doc| doc.is_dirty(cx))
            .and_then(|doc| doc.path.clone());
        self.explorer
            .update(cx, |explorer, _| explorer.set_unsaved(unsaved.as_deref()));
        if self.title != title {
            window.set_window_title(&title);
            self.title = title.into();
            cx.notify();
        }
    }
}

/// Shows a file in place of the current one. With `create`, a file that does not exist is a new
/// one with this name.
pub async fn open(
    shell: &WeakEntity<Shell>,
    path: PathBuf,
    create: bool,
    cx: &mut AsyncWindowContext,
) {
    // Again when the text changed while the file was read.
    loop {
        if !may_discard(shell, cx).await {
            return;
        }
        let version = version(shell, cx);
        match load(shell, &path, create, cx).await {
            Ok(_) if version != self::version(shell, cx) => {}
            Ok(loaded) => {
                // Fails only when the window is gone.
                let _ = shell.update_in(cx, |shell, window, cx| {
                    shell.show(Some(path), loaded, window, cx);
                });
                return;
            }
            Err(err) => {
                let message = format!("Could not open '{}'.", name(&path));
                ask(cx, &message, Some(&err), &["OK"]).await;
                return;
            }
        }
    }
}

fn version(shell: &WeakEntity<Shell>, cx: &AsyncWindowContext) -> Option<u64> {
    let version = shell.read_with(cx, |shell, cx| {
        let doc = shell.document.as_ref()?;
        Some(doc.view.read(cx).editor.alternative_version())
    });
    version.ok().flatten()
}

/// Reads and decodes a file in the background. The error is for the user.
async fn load(
    shell: &WeakEntity<Shell>,
    path: &Path,
    create: bool,
    cx: &AsyncWindowContext,
) -> Result<Loaded, String> {
    let start = shell.read_with(cx, |shell, _| {
        (shell.backend.read(path), shell.settings.eol)
    });
    let (read, eol) = start.map_err(|err| err.to_string())?;
    cx.background_spawn(async move {
        let content = match read.await {
            Err(FileError::NotFound) if create => return Ok(Loaded::new("", eol)),
            content => content.map_err(|err| err.to_string())?,
        };
        let decoded = encoding::decode(content.bytes)
            .ok_or("It is a binary file, or its encoding is not supported.")?;
        Ok(Loaded {
            buffer: TextBuffer::exact(&decoded.text, eol),
            encoding: decoded.encoding,
            exact: decoded.exact,
            on_disk: Expected::Same(content.stat),
        })
    })
    .await
}

/// Asks what to do with unsaved changes. False when they have to stay.
pub(crate) async fn may_discard(shell: &WeakEntity<Shell>, cx: &mut AsyncWindowContext) -> bool {
    let dirty = shell.read_with(cx, |shell, cx| {
        let doc = shell.document.as_ref()?;
        doc.is_dirty(cx).then(|| doc.name())
    });
    let Ok(Some(name)) = dirty else { return true };
    let message = format!("Do you want to save the changes you made to {name}?");
    let detail = "Your changes will be lost if you don't save them.";
    let buttons = ["Save", "Don't Save", "Cancel"];
    match ask(cx, &message, Some(detail), &buttons).await {
        0 => save(shell, false, cx).await,
        1 => {
            // Thrown away: the backup goes too, so the text does not come back at the next start.
            let _ = shell.update(cx, |shell, cx| shell.throw_away_backup(cx));
            true
        }
        _ => false,
    }
}

/// Asks before unsaved changes are given up to read the file again. False when they have to stay.
async fn may_discard_for_reopen(shell: &WeakEntity<Shell>, cx: &mut AsyncWindowContext) -> bool {
    let dirty = shell.read_with(cx, |shell, cx| {
        shell.document.as_ref().is_some_and(|doc| doc.is_dirty(cx))
    });
    if !matches!(dirty, Ok(true)) {
        return true;
    }
    let message =
        "Do you want to revert the active text editor and reopen with a different encoding?";
    let detail = "This will discard any unsaved changes.";
    let buttons = ["Discard Changes and Reopen", "Cancel"];
    // The backup goes once the file is read again, not before: the read may fail.
    ask(cx, message, Some(detail), &buttons).await == 0
}

/// Saves the file, under another name with `save_as`. Returns whether everything is saved: false
/// after a cancelled question, and when the text changed during the save.
async fn save(shell: &WeakEntity<Shell>, save_as: bool, cx: &mut AsyncWindowContext) -> bool {
    save_in(shell, save_as, None, cx).await
}

/// Saves the file, in this encoding when one is given, which the document takes only once the
/// file is written in it.
async fn save_in(
    shell: &WeakEntity<Shell>,
    save_as: bool,
    with: Option<Encoding>,
    cx: &mut AsyncWindowContext,
) -> bool {
    let start = shell.read_with(cx, |shell, cx| {
        let doc = shell.document.as_ref()?;
        let needed =
            save_as || with.is_some() || doc.on_disk == Expected::Missing || doc.is_dirty(cx);
        needed.then(|| {
            (
                doc.path.clone(),
                doc.on_disk,
                with.unwrap_or(doc.encoding),
                doc.exact,
                doc.name(),
            )
        })
    });
    let Ok(Some((own_path, on_disk, mut encoding, exact, own_name))) = start else {
        return true;
    };
    if !exact {
        let message = format!("Some bytes in '{own_name}' are not valid text.");
        let detail = "They are shown as \u{FFFD}. Saving replaces them with that character.";
        let buttons = ["Save Anyway", "Cancel"];
        if ask(cx, &message, Some(detail), &buttons).await != 0 {
            return false;
        }
    }

    let mut target = own_path.clone().filter(|_| !save_as);
    let mut options = WriteOptions {
        expected: on_disk,
        unlock: false,
    };
    loop {
        let path = match target.take() {
            Some(path) => path,
            None => {
                // The dialog asks before it replaces a file.
                options.expected = Expected::Anything;
                match choose_path(own_path.as_deref(), &own_name, cx).await {
                    Some(path) => path,
                    None => return false,
                }
            }
        };
        let error = match write(shell, &path, encoding, options, cx).await {
            Some(Ok(saved)) => return saved,
            Some(Err(error)) => error,
            None => return false,
        };

        let message = format!("Failed to save '{}'.", name(&path));
        match error {
            SaveError::Encoding(error) => {
                let detail = format!("{error}.");
                let buttons = ["Save as UTF-8", "Cancel"];
                if ask(cx, &message, Some(&detail), &buttons).await != 0 {
                    return false;
                }
                encoding = Encoding::UTF8;
                target = Some(path);
            }
            SaveError::File(error) => {
                let mut next = options;
                let first = match error {
                    FileError::Changed | FileError::Exists => {
                        next.expected = Expected::Anything;
                        "Overwrite"
                    }
                    FileError::ReadOnly => {
                        next.unlock = true;
                        "Overwrite"
                    }
                    FileError::Incomplete(_) => {
                        next.expected = Expected::Anything;
                        "Retry"
                    }
                    _ => "Retry",
                };
                let buttons = [first, "Save As...", "Cancel"];
                match ask(cx, &message, Some(&error.to_string()), &buttons).await {
                    0 => {
                        options = next;
                        target = Some(path);
                    }
                    1 => {}
                    _ => return false,
                }
            }
        }
    }
}

async fn choose_path(
    current: Option<&Path>,
    name: &str,
    cx: &mut AsyncWindowContext,
) -> Option<PathBuf> {
    // Without a folder, Windows takes the one that was used last.
    let folder = current.and_then(Path::parent).unwrap_or(Path::new(""));
    let chosen = cx.update(|_, cx| cx.prompt_for_new_path(folder, Some(name)));
    chosen.ok()?.await.ok()?.ok()?
}

/// VS Code's language of a file, from its name and first line, of which VS Code reads at most the
/// first 1000 chars. A new file is plain text, as `files.defaultLanguage` is not set.
fn language_id(path: Option<&Path>, buffer: &TextBuffer) -> &'static str {
    let Some(path) = path else {
        return syntax::PLAINTEXT_LANGUAGE_ID;
    };
    let first_line = (buffer.line_len(1) <= FIRST_LINE_CHARS).then(|| buffer.line(1));
    file_icons::language_id(path, first_line.as_deref())
}

/// Writes the text as it is now. `Ok` says whether it is still the text in the editor afterwards.
/// `None` when the window is gone.
async fn write(
    shell: &WeakEntity<Shell>,
    path: &Path,
    encoding: Encoding,
    options: WriteOptions,
    cx: &mut AsyncWindowContext,
) -> Option<Result<bool, SaveError>> {
    let snapshot = shell.update(cx, |shell, cx| {
        let doc = shell.document.as_ref()?;
        let (buffer, version) = doc.view.update(cx, |view, _| {
            // Undo can go back to the saved text.
            view.editor.push_undo_stop();
            let editor = &view.editor;
            (editor.buffer().clone(), editor.alternative_version())
        });
        Some((shell.backend.clone(), buffer, version))
    });
    let (backend, buffer, version) = snapshot.ok()??;
    let target = path.to_owned();
    let written = cx
        .background_spawn(async move {
            let bytes = encoding.encode(buffer.chunks());
            let bytes = bytes.map_err(SaveError::Encoding)?;
            let written = backend.write(&target, bytes, options).await;
            written.map_err(SaveError::File)
        })
        .await;
    let stat = match written {
        Ok(stat) => stat,
        Err(error) => {
            if let SaveError::File(FileError::Incomplete(_)) = error {
                shell
                    .update_in(cx, |shell, window, cx| {
                        if let Some(doc) = &mut shell.document
                            && doc.path.as_deref() == Some(path)
                        {
                            doc.on_disk = Expected::Anything;
                            shell.update_title(window, cx);
                        }
                    })
                    .ok()?;
            }
            return Some(Err(error));
        }
    };
    let saved = shell.update_in(cx, |shell, window, cx| {
        let doc = shell.document.as_mut()?;
        let renamed = doc.path.as_deref() != Some(path);
        if renamed {
            // As when the file is opened under its new name.
            doc.language_id = language_id(Some(path), doc.view.read(cx).editor.buffer());
            doc.view.update(cx, |view, cx| {
                view.set_language(Language::for_path(path), cx)
            });
        }
        doc.path = Some(path.to_owned());
        doc.encoding = encoding;
        doc.on_disk = Expected::Same(stat);
        doc.deleted = false;
        doc.exact = true;
        doc.saved_version = version;
        doc.save_failed = None;
        let saved = !doc.is_dirty(cx);
        if renamed {
            shell
                .explorer
                .update(cx, |explorer, cx| explorer.show_file(Some(path), cx));
        }
        shell.update_title(window, cx);
        shell.text_changed(window, cx);
        shell.saved(path, window, cx);
        Some(saved)
    });
    saved.ok()?.map(Ok)
}
