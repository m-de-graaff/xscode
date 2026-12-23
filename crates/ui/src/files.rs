//! Opening and saving files, and the questions about them. Follows VS Code 1.150.0's
//! `src/vs/workbench/services/textfile/common/textFileEditorModel.ts`, the messages of
//! `src/vs/workbench/contrib/files/browser/editors/textFileSaveErrorHandler.ts` and
//! `src/vs/workbench/services/dialogs/browser/abstractFileDialogService.ts`.

pub(crate) mod auto_save;
pub(crate) mod encoding_picker;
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
use crate::editors::part::{DocId, GroupId};
use crate::file_icons;
use crate::image_previews::load_for_tab;
use crate::notifications::model::{Action, Actions, ItemId, Notification, Severity};
use crate::shell::Shell;
use editor::Editor;

/// VS Code's names for files that were never saved: `Untitled-1`, `Untitled-2` and so on.
const UNTITLED: &str = "Untitled-";

/// The longest first line that tells the language of a file.
const FIRST_LINE_CHARS: usize = 1000;

/// A file open in the editor area, in a tab.
pub struct Document {
    pub id: DocId,
    pub view: Entity<EditorView>,
    /// `None` for a new file without a name.
    pub path: Option<PathBuf>,
    /// The name of a file that was never saved, such as `Untitled-1`.
    pub untitled: String,
    /// What a file that was never saved is called after its first line, when it is.
    pub content_name: Option<String>,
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
    /// The last save without asking failed: no more of them until a save the user asked for
    /// works. VS Code's error mode.
    save_failed: bool,
    /// The notification of the last save that failed, until the file is saved or reverted.
    save_error: Option<ItemId>,
    /// What the backup is of, and the version it has.
    backed_up: Option<(Resource, u64)>,
    /// The version the timers of auto-save and of the backup were started for.
    seen_version: u64,
    auto_save: Option<Task<()>>,
    backup: Option<Task<()>>,
    /// A Search editor's inputs, above the text.
    pub search: Option<crate::search_editor::SearchEditor>,
    /// A preview of another file, in a tab of its own. It has no text: `view` is empty.
    pub preview: Option<crate::previews::PreviewTab>,
    /// It shows as an image, and its text was not read: `view` is empty.
    pub image_only: bool,
    /// What shows in place of the text, by group.
    pub panes: Vec<crate::editors::panes::Pane>,
    /// What the previews of the file last saw of its views.
    pub(crate) seen_by_previews: std::collections::HashMap<gpui::EntityId, crate::previews::Seen>,
    /// The group `view` is in.
    pub group: GroupId,
    /// Its views in other groups: the same text, with cursors of their own.
    pub twins: Vec<Twin>,
    pub(crate) subscriptions: ViewSubscriptions,
}

/// A view of an open file in a group other than its first view's.
pub struct Twin {
    pub group: GroupId,
    pub view: Entity<EditorView>,
    pub(crate) subscriptions: ViewSubscriptions,
}

/// What the window follows of a view: its changes and its focus.
pub(crate) struct ViewSubscriptions {
    pub _changes: Subscription,
    pub _focus_in: Subscription,
    pub _focus_out: Subscription,
}

/// The text of a file, ready to show.
pub(crate) struct Loaded {
    buffer: TextBuffer,
    encoding: Encoding,
    exact: bool,
    on_disk: Expected,
    /// An image, whose text is not read.
    image: bool,
}

impl Loaded {
    pub(crate) fn into_buffer(self) -> TextBuffer {
        self.buffer
    }

    /// Text that is in no file. `eol` is for text without line breaks.
    pub(crate) fn new(text: &str, eol: Eol) -> Self {
        Self {
            buffer: TextBuffer::exact(text, eol),
            encoding: Encoding::UTF8,
            exact: true,
            on_disk: Expected::Missing,
            image: false,
        }
    }

    /// An image file, as it is on disk.
    pub(crate) fn image(on_disk: Expected) -> Self {
        Self {
            on_disk,
            image: true,
            ..Self::new("", Eol::Lf)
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
    pub fn encoding(&self) -> Encoding {
        self.encoding
    }

    /// The name the save dialog suggests: a Search editor's `suggestFileName`.
    pub(crate) fn save_name(&self, cx: &App) -> String {
        match (&self.search, &self.path) {
            (Some(search), None) => {
                let query = search.view.read(cx).query.read(cx).text();
                crate::search_editor::suggested_file_name(&query)
            }
            _ => self.name(),
        }
    }

    /// The text as it is now counts as saved.
    pub(crate) fn mark_saved(&mut self, cx: &App) {
        self.saved_version = self.view.read(cx).editor.alternative_version();
    }

    pub fn is_dirty(&self, cx: &App) -> bool {
        self.on_disk == Expected::Anything
            || self.view.read(cx).editor.alternative_version() != self.saved_version
    }

    /// Every view of the file: the first one, then those in other groups.
    pub fn views(&self) -> impl Iterator<Item = &Entity<EditorView>> {
        std::iter::once(&self.view).chain(self.twins.iter().map(|twin| &twin.view))
    }

    /// The file's view in a group.
    pub fn view_in(&self, group: GroupId) -> Option<&Entity<EditorView>> {
        if self.group == group {
            return Some(&self.view);
        }
        self.twins
            .iter()
            .find(|twin| twin.group == group)
            .map(|twin| &twin.view)
    }

    /// The group a view is in.
    pub fn group_of(&self, view: gpui::EntityId) -> Option<GroupId> {
        if self.view.entity_id() == view {
            return Some(self.group);
        }
        self.twins
            .iter()
            .find(|twin| twin.view.entity_id() == view)
            .map(|twin| twin.group)
    }

    pub fn name(&self) -> String {
        if let Some(search) = &self.search {
            return match &self.path {
                Some(path) => crate::search_editor::saved_editor_name(path),
                None => crate::search_editor::editor_name(&search.query),
            };
        }
        if let Some(preview) = &self.preview {
            return preview.title();
        }
        match &self.path {
            Some(path) => name(path),
            None => self
                .content_name
                .clone()
                .unwrap_or_else(|| self.untitled.clone()),
        }
    }

    /// The path, or for a file that was never saved its name.
    pub fn path_or_name(&self) -> PathBuf {
        self.path
            .clone()
            .unwrap_or_else(|| PathBuf::from(&self.untitled))
    }
}

pub(crate) fn name(path: &Path) -> String {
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
        self.show_text("", window, cx);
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
                let _ = shell.update(cx, |shell, _| shell.remember_recent_file(&path));
                open(&shell, path, false, cx).await;
            }
        });
    }

    /// `workbench.action.files.save`
    pub fn save_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.command_doc().map(|doc| doc.id) else {
            return;
        };
        self.start(window, cx, async move |shell, cx| {
            save(&shell, id, false, cx).await;
        });
    }

    /// `workbench.action.files.saveAs`
    pub fn save_file_as(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.command_doc().map(|doc| doc.id) else {
            return;
        };
        self.start(window, cx, async move |shell, cx| {
            save(&shell, id, true, cx).await;
        });
    }

    /// `workbench.action.closeWindow`
    pub fn close_window(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.may_close(window, cx) {
            self.save_placement(window, cx);
            window.remove_window();
        }
    }

    /// The explorer deleted files: the open ones among them are closed with their unsaved text,
    /// as VS Code always does for a delete made in the application.
    pub fn files_deleted(
        &mut self,
        paths: &[PathBuf],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        for path in paths {
            self.editor_history.remove(path);
        }
        let gone: Vec<DocId> = self
            .documents
            .iter()
            .filter(|doc| {
                doc.path.as_ref().is_some_and(|open| {
                    paths
                        .iter()
                        .any(|path| backend::relative(path, open).is_some())
                })
            })
            .map(|doc| doc.id)
            .collect();
        for id in gone {
            self.remove_document(id, window, cx);
        }
    }

    /// The explorer moved or renamed open files, or a folder they are in: their editors follow
    /// them, with the language of their new names, and their unsaved text is backed up under
    /// those names.
    pub fn file_moved(
        &mut self,
        from: &Path,
        to: &Path,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.editor_history.rename(from, to);
        let moved: Vec<(DocId, PathBuf)> = self
            .documents
            .iter()
            .filter_map(|doc| {
                let rest = backend::relative(from, doc.path.as_deref()?)?;
                let path = if rest.as_os_str().is_empty() {
                    to.to_owned()
                } else {
                    to.join(rest)
                };
                Some((doc.id, path))
            })
            .collect();
        for (id, path) in moved {
            let Some(doc) = self.doc_mut(id) else {
                continue;
            };
            let language = Language::for_path(&path);
            doc.language_id = language_id(Some(&path), doc.view.read(cx).editor.buffer());
            doc.path = Some(path.clone());
            for view in doc.views() {
                view.update(cx, |view, cx| view.set_language(language, cx));
            }
            self.image_moved(id, &path, cx);
            self.back_up_moved(id, window, cx);
        }
        self.previews_moved(from, to, window, cx);
        self.editor_changed(window, cx);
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
        if let Some(id) = self.doc_by_path(&path) {
            // Enter keeps a preview, as a second click does not.
            if focus_editor {
                self.keep_editor_of(id, cx);
            }
            self.activate_as_text(id, focus_editor, window, cx);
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

    /// Shows text that is in no file, in a new tab.
    pub fn show_text(
        &mut self,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<EditorView> {
        let loaded = Loaded::new(text, self.settings.eol);
        self.show(None, loaded, window, cx)
    }

    /// The first `Untitled-N` that no open file has, as VS Code's `UntitledTextEditorService`.
    pub(crate) fn next_untitled(&self) -> String {
        (1..)
            .map(|counter| format!("{UNTITLED}{counter}"))
            .find(|candidate| {
                !self
                    .documents
                    .iter()
                    .any(|doc| doc.path.is_none() && doc.untitled == *candidate)
            })
            .unwrap_or_default()
    }

    /// Whether the window may close now. If not, it closes later, when the running saves are done
    /// and the question about unsaved changes is answered.
    /// With `files.hotExit`, unsaved text is backed up instead: closing the only window quits the
    /// app, and VS Code then keeps a backup of all unsaved text.
    pub fn may_close(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let dirty = self.documents.iter().any(|doc| doc.is_dirty(cx));
        if !dirty && self.running == 0 {
            self.closed = true;
            return true;
        }
        if !self.closing {
            self.closing = true;
            let hot_exit = self.hot_exit();
            let all: Vec<DocId> = self.documents.iter().map(|doc| doc.id).collect();
            self.start(window, cx, async move |shell, cx| {
                let close = if hot_exit {
                    auto_save::back_up_for_exit(&shell, cx).await
                } else {
                    may_discard(&shell, &all, cx).await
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

    /// Shows a file in a new tab of the active group.
    fn show(
        &mut self,
        path: Option<PathBuf>,
        loaded: Loaded,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<EditorView> {
        // The options of the editor that goes stay with the folder.
        self.keep_find_options(cx);
        let (loaded, search) = split_search_file(path.as_deref(), loaded);
        let id = self.new_document(path, loaded, window, cx);
        if let Some(config) = search {
            self.attach_search_editor(id, Some(&config), window, cx);
        }
        let view = self.documents[self.documents.len() - 1].view.clone();
        let focus_editor = std::mem::replace(&mut self.editor_takes_focus, true);
        self.add_editor(id, focus_editor, window, cx);
        view
    }

    /// A file open in the window, in no tab yet.
    pub(crate) fn new_document(
        &mut self,
        path: Option<PathBuf>,
        loaded: Loaded,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> DocId {
        let id = self.next_doc;
        self.next_doc += 1;
        let untitled = if path.is_none() {
            self.next_untitled()
        } else {
            String::new()
        };
        let doc = self.document(id, path, untitled, loaded, window, cx);
        self.documents.push(doc);
        if self.doc(id).is_some_and(|doc| doc.image_only) {
            self.add_image_pane(id, self.editors.active_group, window, cx);
        }
        id
    }

    /// Shows the file again in its tab, as it was read now.
    pub(crate) fn show_again(
        &mut self,
        id: DocId,
        loaded: Loaded,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(old) = self.doc(id) else {
            return;
        };
        let (path, untitled) = (old.path.clone(), old.untitled.clone());
        let (first, others) = (old.group, old.twins.iter().map(|twin| twin.group));
        let others: Vec<GroupId> = others.collect();
        let focused = old.view.focus_handle(cx).contains_focused(window, cx);
        let (loaded, search) = split_search_file(path.as_deref(), loaded);
        let doc = self.document(id, path, untitled, loaded, window, cx);
        if let Some(old) = self.doc_mut(id) {
            let mut panes = std::mem::take(&mut old.panes);
            if old.image_only {
                panes.clear();
            }
            *old = doc;
            old.panes = panes;
            old.group = first;
        }
        for group in others {
            self.add_twin(group, id, window, cx);
        }
        if let Some(config) = search {
            self.attach_search_editor(id, Some(&config), window, cx);
        }
        if focused {
            self.focus_active_editor(window, cx);
        }
        if let Some(source) = self.doc(id).map(|doc| doc.resource()) {
            self.feed_previews_of(&source, window, cx);
        }
        self.editor_changed(window, cx);
    }

    /// A file's editor and what is known of the file.
    fn document(
        &mut self,
        id: DocId,
        path: Option<PathBuf>,
        untitled: String,
        loaded: Loaded,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Document {
        let language = path.as_deref().and_then(Language::for_path);
        let language_id = language_id(path.as_deref(), &loaded.buffer);
        let options = crate::zen_mode::editor_options(&self.settings, self.in_zen_mode());
        let editor = Editor::new(loaded.buffer, options);
        let (view, subscriptions) = self.new_view(id, editor, language, window, cx);
        let version = view.read(cx).editor.alternative_version();
        Document {
            id,
            path,
            untitled,
            content_name: None,
            language_id,
            encoding: loaded.encoding,
            exact: loaded.exact,
            on_disk: loaded.on_disk,
            deleted: false,
            saved_version: version,
            save_failed: false,
            save_error: None,
            backed_up: None,
            seen_version: version,
            auto_save: None,
            backup: None,
            search: None,
            preview: None,
            image_only: loaded.image,
            panes: Vec::new(),
            seen_by_previews: Default::default(),
            group: self.editors.active_group,
            twins: Vec::new(),
            subscriptions,
            view,
        }
    }

    /// A view of a file's editor, followed by the window.
    pub(crate) fn new_view(
        &mut self,
        id: DocId,
        editor: Editor,
        language: Option<Language>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (Entity<EditorView>, ViewSubscriptions) {
        let view = cx.new(|cx| {
            let mut view = EditorView::from_editor(editor, cx);
            view.set_language(language, cx);
            view
        });
        self.apply_find_options(&view, cx);
        let focus = view.focus_handle(cx);
        let id_of_view = view.entity_id();
        let subscriptions = ViewSubscriptions {
            _changes: cx.observe_in(&view, window, move |shell, _, window, cx| {
                shell.view_changed(id, id_of_view, window, cx);
            }),
            _focus_in: cx.on_focus_in(&focus, window, move |shell, window, cx| {
                shell.view_focused(id, id_of_view, window, cx);
            }),
            _focus_out: cx.on_focus_out(&focus, window, move |shell, _, window, cx| {
                shell.focus_left_editor(id, window, cx);
            }),
        };
        (view, subscriptions)
    }

    /// A view changed: the file's other views take its edits, and the window follows.
    pub(crate) fn view_changed(
        &mut self,
        id: DocId,
        changed: gpui::EntityId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(doc) = self.doc(id) {
            for view in doc.views() {
                if view.entity_id() != changed {
                    view.update(cx, |view, cx| {
                        if view.editor.sync() {
                            view.changed(crate::editor_view::Reveal::Nothing, cx);
                        }
                    });
                }
            }
        }
        self.sync_previews(id, changed, cx);
        self.refresh_untitled_name(id, cx);
        self.keep_if_dirty(id, cx);
        self.update_title(window, cx);
        self.text_changed(id, window, cx);
    }

    /// The editor calls this for every change, and for every blink of the cursor. VS Code's
    /// `window.title`: `${dirty}${activeEditorShort}${separator}${rootName}${separator}${appName}`.
    pub(crate) fn update_title(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.sync_open_editors(cx);
        let mut parts = Vec::new();
        if let Some(doc) = self.active_doc() {
            let dirty = if doc.is_dirty(cx) { "\u{25cf} " } else { "" };
            parts.push(format!("{dirty}{}", doc.name()));
        }
        if let Some(workspace) = &self.workspace {
            parts.push(workspace.name());
        }
        parts.push(WINDOW_TITLE.into());
        let title = parts.join(" - ");
        let unsaved = self
            .documents
            .iter()
            .filter(|doc| doc.is_dirty(cx))
            .filter_map(|doc| doc.path.clone())
            .collect();
        self.explorer
            .update(cx, |explorer, _| explorer.set_unsaved(unsaved));
        if self.title != title {
            window.set_window_title(&title);
            self.title = title.into();
            cx.notify();
        }
    }
}

/// A `.code-search` file read: its settings, and its results as the text to show.
fn split_search_file(
    path: Option<&Path>,
    loaded: Loaded,
) -> (Loaded, Option<crate::search_editor::SearchConfig>) {
    if !path.is_some_and(crate::search_editor::is_search_file) {
        return (loaded, None);
    }
    let text = loaded.buffer.text();
    // A query that does not parse leaves the file as text.
    let Ok((config, body)) = crate::search_editor::parse_serialized(&text) else {
        return (loaded, None);
    };
    let loaded = Loaded {
        buffer: TextBuffer::exact(&body, Eol::Lf),
        ..loaded
    };
    (loaded, Some(config))
}

/// Shows a file in a tab: its own when it is open, else a new one. With `create`, a file that does
/// not exist is a new one with this name.
pub async fn open(
    shell: &WeakEntity<Shell>,
    path: PathBuf,
    create: bool,
    cx: &mut AsyncWindowContext,
) {
    let shown = shell.update_in(cx, |shell, window, cx| {
        let id = shell.doc_by_path(&path)?;
        let focus = std::mem::replace(&mut shell.editor_takes_focus, true);
        if focus {
            shell.keep_editor_of(id, cx);
        }
        shell.activate_as_text(id, focus, window, cx);
        Some(())
    });
    if !matches!(shown, Ok(None)) {
        return;
    }
    match load_for_tab(shell, &path, create, cx).await {
        Ok(loaded) => {
            // Fails only when the window is gone.
            let _ = shell.update_in(cx, |shell, window, cx| {
                // Opened another way while it was read.
                if let Some(id) = shell.doc_by_path(&path) {
                    shell.activate_editor(id, true, window, cx);
                } else {
                    shell.show(Some(path), loaded, window, cx);
                }
            });
        }
        Err(err) => {
            let message = format!("Could not open '{}'.", name(&path));
            ask(cx, &message, Some(&err), &["OK"]).await;
        }
    }
}

/// Reads and decodes a file in the background. The error is for the user.
pub(crate) async fn load(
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
            image: false,
        })
    })
    .await
}

/// `MAX_CONFIRM_FILES`: the most names the question lists.
const MAX_CONFIRM_FILES: usize = 10;

/// Asks what to do with the unsaved changes of these files, in one question as VS Code's
/// `showSaveConfirm`. False when they have to stay.
pub(crate) async fn may_discard(
    shell: &WeakEntity<Shell>,
    docs: &[DocId],
    cx: &mut AsyncWindowContext,
) -> bool {
    let dirty = shell.read_with(cx, |shell, cx| {
        docs.iter()
            .filter_map(|id| shell.doc(*id))
            .filter(|doc| doc.is_dirty(cx))
            .map(|doc| (doc.id, doc.name()))
            .collect::<Vec<_>>()
    });
    let Ok(dirty) = dirty else { return true };
    if dirty.is_empty() {
        return true;
    }
    let mut detail = "Your changes will be lost if you don't save them.".to_owned();
    let (message, save_label) = if let [(_, name)] = dirty.as_slice() {
        (
            format!("Do you want to save the changes you made to {name}?"),
            "Save",
        )
    } else {
        let mut names: Vec<String> = dirty
            .iter()
            .take(MAX_CONFIRM_FILES)
            .map(|(_, name)| name.clone())
            .collect();
        match dirty.len().saturating_sub(MAX_CONFIRM_FILES) {
            0 => {}
            1 => names.push("...1 additional file not shown".into()),
            more => names.push(format!("...{more} additional files not shown")),
        }
        names.push(String::new());
        detail = format!("{}\n{detail}", names.join("\n"));
        (
            format!(
                "Do you want to save the changes to the following {} files?",
                dirty.len()
            ),
            "Save All",
        )
    };
    let buttons = [save_label, "Don't Save", "Cancel"];
    match ask(cx, &message, Some(&detail), &buttons).await {
        0 => {
            for (id, _) in dirty {
                if !save(shell, id, false, cx).await {
                    return false;
                }
            }
            true
        }
        1 => {
            // Thrown away: the backups go too, so the text does not come back at the next start.
            let _ = shell.update(cx, |shell, cx| {
                for (id, _) in &dirty {
                    shell.throw_away_backup(*id, cx);
                }
            });
            true
        }
        _ => false,
    }
}

/// Asks before unsaved changes are given up to read the file again. False when they have to stay.
async fn may_discard_for_reopen(
    shell: &WeakEntity<Shell>,
    id: DocId,
    cx: &mut AsyncWindowContext,
) -> bool {
    let dirty = shell.read_with(cx, |shell, cx| {
        shell.doc(id).is_some_and(|doc| doc.is_dirty(cx))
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

/// Saves a file the window changed itself, as Replace in Files does.
pub(crate) async fn save_doc(
    shell: &WeakEntity<Shell>,
    id: DocId,
    cx: &mut AsyncWindowContext,
) -> bool {
    save(shell, id, false, cx).await
}

/// Saves the file, under another name with `save_as`. Returns whether everything is saved: false
/// after a cancelled question, and when the text changed during the save.
async fn save(
    shell: &WeakEntity<Shell>,
    id: DocId,
    save_as: bool,
    cx: &mut AsyncWindowContext,
) -> bool {
    save_in(shell, id, save_as, None, None, cx).await
}

/// Saves the file, in this encoding when one is given, which the document takes only once the
/// file is written in it.
async fn save_in(
    shell: &WeakEntity<Shell>,
    id: DocId,
    save_as: bool,
    with: Option<Encoding>,
    again: Option<(Option<PathBuf>, WriteOptions)>,
    cx: &mut AsyncWindowContext,
) -> bool {
    let start = shell.read_with(cx, |shell, cx| {
        let doc = shell.doc(id)?;
        // A preview has nothing to save.
        if !doc.has_text() {
            return None;
        }
        let needed =
            save_as || with.is_some() || doc.on_disk == Expected::Missing || doc.is_dirty(cx);
        needed.then(|| {
            (
                doc.path.clone(),
                doc.on_disk,
                with.unwrap_or(doc.encoding),
                doc.exact,
                doc.name(),
                doc.save_name(cx),
            )
        })
    });
    let Ok(Some((own_path, on_disk, mut encoding, exact, own_name, save_name))) = start else {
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
    // A button of the notification of a save that failed: to the file it names, or without one to
    // the document's own, which may have been renamed since.
    if let Some((path, again)) = again {
        target = path.or(target);
        options = again;
    }
    loop {
        let path = match target.take() {
            Some(path) => path,
            None => {
                // The dialog asks before it replaces a file.
                options.expected = Expected::Anything;
                match choose_path(own_path.as_deref(), &save_name, cx).await {
                    Some(path) => path,
                    None => return false,
                }
            }
        };
        let error = match write(shell, id, &path, encoding, options, cx).await {
            Some(Ok(saved)) => return saved,
            Some(Err(error)) => error,
            None => return false,
        };

        match error {
            SaveError::Encoding(error) => {
                let message = format!("Failed to save '{}'.", name(&path));
                let detail = format!("{error}.");
                let buttons = ["Save as UTF-8", "Cancel"];
                if ask(cx, &message, Some(&detail), &buttons).await != 0 {
                    return false;
                }
                encoding = Encoding::UTF8;
                target = Some(path);
            }
            error @ SaveError::File(_) => {
                let _ = shell.update(cx, |shell, cx| {
                    shell.save_failed(id, &path, encoding, options, &error, cx)
                });
                return false;
            }
        }
    }
}

impl Shell {
    /// `TextFileSaveErrorHandler.onSaveError`: an error notification, one for each file, with
    /// VS Code's message and buttons. `encoding` and `options` are those of the write that failed,
    /// and the buttons save in that encoding: the document takes it only once it is written.
    fn save_failed(
        &mut self,
        id: DocId,
        path: &Path,
        encoding: Encoding,
        options: WriteOptions,
        error: &SaveError,
        cx: &mut Context<Self>,
    ) {
        let name = name(path);
        // Save As... can fail for another file than the document's own.
        let own = self
            .doc(id)
            .is_some_and(|doc| doc.path.as_deref() == Some(path));
        let target = (!own).then(|| path.to_owned());
        let save_again = move |options: WriteOptions| {
            let target = target.clone();
            move |shell: &mut Shell, window: &mut Window, cx: &mut Context<Shell>| {
                let again = Some((target.clone(), options));
                shell.start(window, cx, async move |shell, cx| {
                    save_in(&shell, id, false, Some(encoding), again, cx).await;
                });
            }
        };
        let save_as = || {
            Action::new(
                "workbench.files.action.saveModelAs",
                "Save As...",
                move |shell, window, cx| {
                    shell.start(window, cx, async move |shell, cx| {
                        save_in(&shell, id, true, Some(encoding), None, cx).await;
                    });
                },
            )
        };
        // Reads the document's own file again: no answer to a problem with another.
        let revert = || {
            own.then(|| {
                Action::new(
                    "workbench.files.action.revertModel",
                    "Revert",
                    move |shell, window, cx| {
                        shell.start(window, cx, async move |shell, cx| {
                            outside::revert(&shell, id, cx).await;
                        });
                    },
                )
            })
        };
        let (message, primary) = match error {
            // Dirty write prevention. VS Code's Compare needs a diff editor.
            SaveError::File(FileError::Changed | FileError::Exists) => (
                format!(
                    "Failed to save '{name}': The content of the file is newer. Please compare \
                     your version with the file contents or overwrite the content of the file \
                     with your changes."
                ),
                vec![Action::new(
                    "workbench.files.action.saveIgnoreModifiedSince",
                    "Overwrite",
                    save_again(WriteOptions {
                        expected: Expected::Anything,
                        ..options
                    }),
                )],
            ),
            SaveError::File(FileError::ReadOnly) => (
                format!(
                    "Failed to save '{name}': File is read-only. Select 'Overwrite' to attempt \
                     to make it writeable."
                ),
                vec![
                    Action::new(
                        "workbench.files.action.unlock",
                        "Overwrite",
                        save_again(WriteOptions {
                            unlock: true,
                            ..options
                        }),
                    ),
                    save_as(),
                ]
                .into_iter()
                .chain(revert())
                .collect(),
            ),
            error => {
                let mut again = options;
                // A write that stopped halfway changed the file.
                if let SaveError::File(FileError::Incomplete(_)) = error {
                    again.expected = Expected::Anything;
                }
                (
                    format!("Failed to save '{name}': {}", error.message()),
                    vec![
                        Action::new(
                            "workbench.files.action.saveModel",
                            "Retry",
                            save_again(again),
                        ),
                        save_as(),
                    ]
                    .into_iter()
                    .chain(revert())
                    .collect(),
                )
            }
        };
        let notification = Notification::new(Severity::Error, message)
            .with_id(&format!("save-error-{id}"))
            .with_actions(Actions {
                primary,
                secondary: Vec::new(),
            });
        let item = self.notify(notification, cx);
        if let Some(doc) = self.doc_mut(id) {
            doc.save_error = item;
        }
    }

    /// The file was saved, reverted or closed: its save error goes, with its notification.
    pub(crate) fn close_save_error(&mut self, id: DocId, cx: &mut Context<Self>) {
        let Some(doc) = self.doc_mut(id) else {
            return;
        };
        doc.save_failed = false;
        if let Some(item) = doc.save_error.take() {
            self.notifications
                .update(cx, |notifications, cx| notifications.close(item, cx));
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
    id: DocId,
    path: &Path,
    encoding: Encoding,
    options: WriteOptions,
    cx: &mut AsyncWindowContext,
) -> Option<Result<bool, SaveError>> {
    let snapshot = shell.update(cx, |shell, cx| {
        let doc = shell.doc(id)?;
        let (buffer, version) = doc.view.update(cx, |view, _| {
            // Undo can go back to the saved text.
            view.editor.push_undo_stop();
            let editor = &view.editor;
            (editor.buffer().clone(), editor.alternative_version())
        });
        // `serializeForDisk`: a Search editor's settings, a blank line, then its results.
        let header = doc.search.as_ref().map(|search| {
            let config = search.view.read(cx).config(cx);
            crate::search_editor::serialize_config(&config) + "\n"
        });
        Some((shell.backend.clone(), buffer, version, header))
    });
    let (backend, buffer, version, header) = snapshot.ok()??;
    let target = path.to_owned();
    let written = cx
        .background_spawn(async move {
            let bytes = encoding.encode(header.as_deref().into_iter().chain(buffer.chunks()));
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
                        if let Some(doc) = shell.doc_mut(id)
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
        let doc = shell.doc_mut(id)?;
        let renamed = doc.path.as_deref() != Some(path);
        if renamed {
            // As when the file is opened under its new name.
            doc.language_id = language_id(Some(path), doc.view.read(cx).editor.buffer());
            doc.view.update(cx, |view, cx| {
                view.set_language(Language::for_path(path), cx)
            });
        }
        let old = doc.resource();
        doc.path = Some(path.to_owned());
        let new = doc.resource();
        doc.encoding = encoding;
        doc.on_disk = Expected::Same(stat);
        doc.deleted = false;
        doc.exact = true;
        doc.saved_version = version;
        let saved = !doc.is_dirty(cx);
        shell.close_save_error(id, cx);
        if renamed {
            shell.previews_saved_as(&old, &new, window, cx);
            shell.editor_changed(window, cx);
        }
        shell.update_title(window, cx);
        shell.text_changed(id, window, cx);
        shell.saved(path, window, cx);
        Some(saved)
    });
    saved.ok()?.map(Ok)
}
