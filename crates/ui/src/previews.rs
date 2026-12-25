//! Markdown previews in tabs, as VS Code 1.150.0's
//! `extensions/markdown-language-features/src/preview/previewManager.ts` and `preview.ts` keep
//! them, with the commands of `src/commands` (MIT, Copyright (c) Microsoft Corporation). A
//! preview follows the Markdown file that is edited last; a group has at most one of those.

use std::path::{Path, PathBuf};

use backend::FileChange;
use buffer::{Eol, Position, Selection};
use editor::Affinity;
use gpui::{
    AppContext, AsyncWindowContext, Context, Entity, EntityId, Pixels, Point, WeakEntity, Window,
};
use state::Resource;

use crate::context_menu::entries;
use crate::editor_view::EditorView;
use crate::editors::group_model::OpenOptions;
use crate::editors::panes::{Pane, PaneContent};
use crate::editors::part::{DocId, GroupId};
use crate::file_icons;
use crate::files::{Document, Loaded, load};
use crate::go_to_file::select_in;
use crate::image_viewer::copy_picture;
use crate::links::{self, Target};
use crate::markdown_preview::{MarkdownPreview, MenuImage, PreviewEvent};
use crate::shell::Shell;
use crate::workspace::MenuOwner;

/// A Markdown preview with a tab of its own: VS Code's `DynamicMarkdownPreview`.
#[derive(Debug, Clone, PartialEq)]
pub struct PreviewTab {
    /// The file it shows, open or not.
    pub source: Resource,
    /// Whether it stays at its file when another one is edited.
    pub locked: bool,
    /// The group its file was in when it opened: where the file opens again.
    pub source_group: GroupId,
}

impl PreviewTab {
    /// `#getPreviewTitle`
    pub fn title(&self) -> String {
        let name = match &self.source {
            Resource::File(path) => path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default(),
            Resource::Untitled(name) => name.clone(),
        };
        if self.locked {
            format!("[Preview] {name}")
        } else {
            format!("Preview {name}")
        }
    }
}

/// What the previews of a file saw of one of its views, to know what changed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Seen {
    version: u64,
    line: Option<f64>,
    selected: usize,
}

impl Seen {
    fn of(view: &EditorView) -> Self {
        Self {
            version: view.editor.version(),
            line: view.visible_line(),
            // VS Code's first selection is the primary one.
            selected: view.editor.selections()[0].head.line - 1,
        }
    }
}

impl Document {
    /// The file that the previews in this tab show.
    pub(crate) fn preview_source(&self) -> Resource {
        match &self.preview {
            Some(tab) => tab.source.clone(),
            None => self.resource(),
        }
    }
}

impl EditorView {
    /// `getVisibleLine`: the first line that shows all of its height, from 0, and how far into it
    /// that is when it wraps. `None` before it is drawn.
    pub(crate) fn visible_line(&self) -> Option<f64> {
        let line_height = f64::from(self.font.as_ref()?.line_height);
        let row = (self.scroll.top() / line_height - 1e-6).ceil().max(0.0) as usize + 1;
        let row = self.editor.view_row(row);
        let length = self.editor.buffer().line_len(row.line) as f64;
        Some((row.line - 1) as f64 + (row.start_column - 1) as f64 / (length + 2.0))
    }

    /// `scrollEditorToLine`
    fn show_line_at_top(&mut self, line: f64, cx: &mut Context<Self>) {
        if self.font.is_some() {
            self.scroll_line_to_top(line);
        } else {
            self.top_line = Some(line);
        }
        cx.notify();
    }

    /// `revealRange` with `AtTop`.
    pub(crate) fn scroll_line_to_top(&mut self, line: f64) {
        let Some(font) = &self.font else { return };
        let line_height = f64::from(font.line_height);
        let buffer = self.editor.buffer();
        let line = line.max(0.0);
        let at = if line as usize >= buffer.line_count() {
            Position::new(buffer.line_count(), 1)
        } else {
            let number = line as usize + 1;
            let column = (line.fract() * buffer.line_len(number) as f64) as usize;
            Position::new(number, column + 1)
        };
        let row = self.editor.to_view(at, Affinity::Right).row;
        self.scroll
            .scroll_to(self.scroll.left(), (row - 1) as f64 * line_height);
    }
}

/// `markdownLanguageIds`
pub fn is_markdown(language_id: &str) -> bool {
    matches!(
        language_id,
        "markdown" | "prompt" | "instructions" | "chatagent" | "skill"
    )
}

/// The id of the editor that shows a Markdown file as its preview, in the file's own tab.
pub const PREVIEW_EDITOR: &str = "vscode.markdown.preview.editor";

/// Whether a file is Markdown, by its name.
pub fn is_markdown_file(path: &Path) -> bool {
    is_markdown(file_icons::language_id(path, None))
}

impl Shell {
    /// `markdown.showPreview`
    pub fn show_preview(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.preview_of_editor(false, false, window, cx);
    }

    /// `markdown.showPreviewToSide`
    pub fn show_preview_to_side(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.preview_of_editor(true, false, window, cx);
    }

    /// `markdown.showLockedPreviewToSide`
    pub fn show_locked_preview_to_side(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.preview_of_editor(true, true, window, cx);
    }

    /// `markdown.preview.toggleLock`: the active preview stays at its file, or follows again.
    pub fn toggle_preview_lock(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (_, Some(id)) = self.command_target() else {
            return;
        };
        let Some(tab) = self.doc_mut(id).and_then(|doc| doc.preview.as_mut()) else {
            return;
        };
        tab.locked = !tab.locked;
        self.close_redundant_previews(id, window, cx);
        self.update_title(window, cx);
        cx.notify();
    }

    /// `markdown.preview.refresh`: all previews read their file and their images again.
    pub fn refresh_previews(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let previews: Vec<_> = self
            .documents
            .iter()
            .flat_map(|doc| doc.panes.iter().map(|pane| (pane, doc.preview_source())))
            .filter_map(|(pane, source)| Some((pane.content.markdown()?.clone(), source)))
            .collect();
        for (preview, source) in previews {
            preview.update(cx, |preview, cx| preview.reload_images(cx));
            self.feed_preview(&preview, &source, window, cx);
        }
    }

    /// `markdown.reopenAsPreview`: the tab shows the preview of its file in place of the text.
    pub fn reopen_as_preview(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (group, Some(id)) = self.command_target() else {
            return;
        };
        let line = match self.doc(id) {
            Some(doc) if doc.pane_in(group).is_none() && is_markdown(doc.language_id) => doc
                .view_in(group)
                .and_then(|view| view.read(cx).visible_line()),
            _ => return,
        };
        self.show_as_preview(group, id, line, window, cx);
        self.focus_group(group, window, cx);
    }

    /// `markdown.reopenAsSource`: the tab shows the text of its file again.
    pub fn reopen_as_source(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (group, Some(id)) = self.command_target() else {
            return;
        };
        if self.show_as_text(group, id, cx) {
            self.focus_group(group, window, cx);
        }
    }

    /// `markdown.togglePreview`
    pub fn toggle_preview(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (group, Some(id)) = self.command_target() else {
            return;
        };
        if self.doc(id).is_some_and(|doc| doc.pane_in(group).is_some()) {
            self.reopen_as_source(window, cx);
        } else {
            self.reopen_as_preview(window, cx);
        }
    }

    /// Puts a preview in place of a file's text in a group, with this line at the top.
    pub(crate) fn show_as_preview(
        &mut self,
        group: GroupId,
        id: DocId,
        line: Option<f64>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (preview, pane) = self.markdown_pane(id, group, window, cx);
        let Some(doc) = self.doc_mut(id) else {
            return;
        };
        let source = doc.resource();
        doc.panes.push(pane);
        self.feed_preview(&preview, &source, window, cx);
        self.previews_saw(&source, cx);
        if let Some(line) = line {
            preview.update(cx, |preview, cx| preview.reveal_line(line, cx));
        }
        cx.notify();
    }

    /// Takes the preview of a file's text away in a group. The text goes to where the user
    /// scrolled in the preview. Returns whether there was one; a preview with a tab of its own
    /// stays, and an image whose text is not known.
    pub(crate) fn show_as_text(
        &mut self,
        group: GroupId,
        id: DocId,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(doc) = self.doc_mut(id).filter(|doc| doc.has_text()) else {
            return false;
        };
        let Some(at) = doc.panes.iter().position(|pane| pane.group == group) else {
            return false;
        };
        let line = match doc.panes.remove(at).content {
            PaneContent::Markdown(preview) => {
                preview.update(cx, |preview, _| preview.take_scrolled_line())
            }
            PaneContent::Image(_) => None,
        };
        if let (Some(line), Some(view)) = (line, doc.view_in(group)) {
            view.update(cx, |view, cx| view.show_line_at_top(line, cx));
        }
        cx.notify();
        true
    }

    /// A tab opened in another group too: it shows the preview there when it does here.
    pub(crate) fn copy_pane(
        &mut self,
        id: DocId,
        from: GroupId,
        to: GroupId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(doc) = self.doc(id) else {
            return;
        };
        let there = doc.pane_in(to).cloned();
        match (doc.pane_in(from), there) {
            _ if doc.is_singleton() => {}
            (Some(PaneContent::Markdown(preview)), None) => {
                let line = preview.read(cx).line();
                self.show_as_preview(to, id, line, window, cx);
            }
            (Some(PaneContent::Image(viewer)), there) => {
                let state = viewer.read(cx).view_state();
                // An image that has no text is there already.
                if there.is_none() {
                    self.add_image_pane(id, to, window, cx);
                }
                let copy = self
                    .doc(id)
                    .and_then(|doc| doc.pane_in(to)?.image().cloned());
                if let Some(copy) = copy {
                    copy.update(cx, |copy, cx| copy.restore(state, cx));
                }
            }
            _ => {}
        }
    }

    /// `showPreview` of the file a command works on. In a preview it shows the file.
    fn preview_of_editor(
        &mut self,
        beside: bool,
        locked: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (group, Some(id)) = self.command_target() else {
            return;
        };
        let Some(doc) = self.doc(id) else {
            return;
        };
        // With no text editor active, VS Code shows the source.
        if self.editors.menu_editor.is_none() && doc.pane_in(group).is_some() {
            self.show_source(window, cx);
            return;
        }
        let source = doc.preview_source();
        if self.editors.active_group != group {
            self.focus_group(group, window, cx);
        }
        self.open_preview(source, beside, locked, window, cx);
    }

    /// `markdown.showPreview` on files chosen in the explorer.
    pub(crate) fn preview_files(
        &mut self,
        paths: Vec<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        for path in paths {
            self.open_preview(Resource::File(path), false, false, window, cx);
        }
    }

    /// `openDynamicPreview`: the preview that the group has, or a new one.
    fn open_preview(
        &mut self,
        source: Resource,
        beside: bool,
        locked: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let source_group = self.editors.active_group;
        let group = if beside {
            self.side_group()
        } else {
            source_group
        };
        let tab = PreviewTab {
            source: source.clone(),
            locked,
            source_group,
        };
        // Only the text of the file itself says where to open it.
        let line = self
            .active_text_doc()
            .filter(|doc| doc.resource() == source)
            .and_then(|doc| doc.view_in(source_group))
            .and_then(|view| view.read(cx).visible_line());
        let id = match self.matching_preview(group, &tab, None) {
            Some(id) => id,
            None => self.new_preview(group, tab, window, cx),
        };
        self.activate_editor_in(group, id, true, window, cx);
        self.update_preview(id, source, line, window, cx);
    }

    /// `matchesResource`: the preview of a group that shows this too, or that would once it
    /// follows. Not `except`.
    pub(crate) fn matching_preview(
        &self,
        group: GroupId,
        tab: &PreviewTab,
        except: Option<DocId>,
    ) -> Option<DocId> {
        self.documents
            .iter()
            .filter(|doc| doc.group == group && Some(doc.id) != except)
            .find(|doc| {
                doc.preview.as_ref().is_some_and(|other| {
                    other.locked == tab.locked && (!tab.locked || other.source == tab.source)
                })
            })
            .map(|doc| doc.id)
    }

    /// A preview in a new tab of a group.
    pub(crate) fn new_preview(
        &mut self,
        group: GroupId,
        tab: PreviewTab,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> DocId {
        let id = self.preview_document(group, tab, window, cx);
        if let Some(group) = self.editors.group_mut(group) {
            group.model.open(
                id,
                OpenOptions {
                    pinned: true,
                    active: true,
                    ..OpenOptions::default()
                },
            );
        }
        self.read_previewed(id, window, cx);
        id
    }

    /// A preview with a tab of its own, in no group yet, and without its text.
    pub(crate) fn preview_document(
        &mut self,
        group: GroupId,
        tab: PreviewTab,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> DocId {
        // The text behind it stays empty.
        let id = self.new_document(None, Loaded::new("", Eol::Lf), window, cx);
        let (_, pane) = self.markdown_pane(id, group, window, cx);
        if let Some(doc) = self.doc_mut(id) {
            // Not a file that was never saved: it takes none of their names.
            doc.untitled = String::new();
            doc.group = group;
            doc.preview = Some(tab);
            doc.panes.push(pane);
        }
        id
    }

    /// Gives a preview in a tab of its own the text of its file.
    pub(crate) fn read_previewed(
        &mut self,
        id: DocId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(doc) = self.doc(id) else {
            return;
        };
        let source = doc.preview_source();
        let preview = doc
            .panes
            .iter()
            .find_map(|pane| pane.content.markdown().cloned());
        if let Some(preview) = preview {
            self.feed_preview(&preview, &source, window, cx);
        }
    }

    /// A Markdown preview for a file's tab.
    pub(crate) fn markdown_pane(
        &mut self,
        id: DocId,
        group: GroupId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (Entity<MarkdownPreview>, Pane) {
        let options = self.settings.markdown_preview.clone();
        let editor = self.settings.editor.clone();
        let backend = self.backend.clone();
        let preview = cx.new(|cx| MarkdownPreview::new(backend, options, &editor, cx));
        let events = cx.subscribe_in(&preview, window, |shell, preview, event, window, cx| {
            shell.preview_event(preview, event, window, cx);
        });
        let content = PaneContent::Markdown(preview.clone());
        let focus = self.follow_pane(id, &content, window, cx);
        let pane = Pane {
            group,
            content,
            _subscriptions: vec![events, focus],
        };
        (preview, pane)
    }

    fn preview_event(
        &mut self,
        preview: &Entity<MarkdownPreview>,
        event: &PreviewEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            PreviewEvent::OpenLink(href) => self.open_preview_link(preview, href, window, cx),
            PreviewEvent::ImageMenu(image, position) => {
                self.open_preview_image_menu(preview, image, *position, window, cx);
            }
            PreviewEvent::Refresh => {
                if let Some((_, source)) = self.previewed(preview) {
                    self.feed_preview(preview, &source, window, cx);
                }
            }
            PreviewEvent::Scrolled(line) => self.preview_scrolled(preview, *line, cx),
            PreviewEvent::DoubleClicked(line) => {
                let Some((id, source)) = self.previewed(preview) else {
                    return;
                };
                let group = self.doc(id).and_then(|doc| match &doc.preview {
                    Some(tab) => Some(tab.source_group),
                    None => doc
                        .panes
                        .iter()
                        .find(|pane| pane.content.entity_id() == preview.entity_id())
                        .map(|pane| pane.group),
                });
                let group = group.unwrap_or(self.editors.active_group);
                self.open_source(&source, group, Some(*line), window, cx);
            }
        }
    }

    /// The menu of an image in a preview.
    fn open_preview_image_menu(
        &mut self,
        preview: &Entity<MarkdownPreview>,
        image: &MenuImage,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mut items = vec![self.menu_item("Copy Image", "_markdown.copyImage", cx)];
        if image.is_local() {
            items.push(self.menu_item("Open Image", "_markdown.openImage", cx));
        }
        self.menu_image = Some((preview.clone(), image.clone()));
        let entries = entries(vec![items]);
        self.show_context_menu(entries, position, MenuOwner::Editors, window, cx);
    }

    /// `_markdown.copyImage`: the image the menu was opened on.
    pub fn copy_preview_image(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        if let Some((_, image)) = &self.menu_image {
            copy_picture(&image.picture, cx);
        }
    }

    /// `_markdown.openImage`
    pub fn open_preview_image(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some((preview, image)) = self.menu_image.clone() {
            self.open_preview_link(&preview, &image.src, window, cx);
        }
    }

    /// `#onDidClickPreviewLink`
    fn open_preview_link(
        &mut self,
        preview: &Entity<MarkdownPreview>,
        href: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((id, source)) = self.previewed(preview) else {
            return;
        };
        let document = match &source {
            Resource::File(path) => Some(path.as_path()),
            Resource::Untitled(_) => None,
        };
        let root = self
            .workspace
            .as_ref()
            .map(|workspace| workspace.folder.as_path());
        let (path, fragment) = match links::resolve(href, document, root) {
            Some(Target::External(address)) => {
                cx.open_url(&address);
                return;
            }
            Some(Target::Path { path, fragment }) => (path, fragment),
            None => return,
        };
        let backend = self.backend.clone();
        self.start(window, cx, async move |shell, cx| {
            let mut path = path;
            let mut is_folder = false;
            match backend.stat(&path).await {
                Ok(stat) => is_folder = stat.is_folder,
                // `[a](notes)` is `notes.md`.
                Err(_) if path.extension().is_none() => {
                    let with_extension = path.with_extension("md");
                    if backend.stat(&with_extension).await.is_ok() {
                        path = with_extension;
                    }
                }
                Err(_) => {}
            }
            if is_folder {
                let _ = shell.update_in(cx, |shell, window, cx| {
                    shell.show_explorer(window, cx);
                    shell
                        .explorer
                        .update(cx, |explorer, cx| explorer.reveal_file(&path, cx));
                });
            } else {
                open_linked_file(&shell, id, path, fragment, cx).await;
            }
        });
    }

    /// The tab a preview is in, and the file it shows.
    fn previewed(&self, preview: &Entity<MarkdownPreview>) -> Option<(DocId, Resource)> {
        let doc = self.documents.iter().find(|doc| {
            let mut panes = doc.panes.iter();
            panes.any(|pane| pane.content.entity_id() == preview.entity_id())
        })?;
        Some((doc.id, doc.preview_source()))
    }

    /// The previews of a file.
    fn previews_of(&self, source: &Resource) -> Vec<Entity<MarkdownPreview>> {
        self.documents
            .iter()
            .filter(|doc| !doc.panes.is_empty() && doc.preview_source() == *source)
            .flat_map(|doc| &doc.panes)
            .filter_map(|pane| pane.content.markdown().cloned())
            .collect()
    }

    /// `#onDidScrollPreview`: the text of the file, where it shows, goes to the same line. The
    /// file's other previews follow it.
    fn preview_scrolled(
        &mut self,
        preview: &Entity<MarkdownPreview>,
        line: f64,
        cx: &mut Context<Self>,
    ) {
        if !self.settings.markdown_preview.scroll_editor_with_preview {
            return;
        }
        let Some((_, source)) = self.previewed(preview) else {
            return;
        };
        let Some(id) = self.doc_of(&source).map(|doc| doc.id) else {
            return;
        };
        let mut views = Vec::new();
        for group in self.editors.ids() {
            let shown = self
                .editors
                .group(group)
                .and_then(|group| group.model.active());
            if shown == Some(&id) {
                views.extend(self.group_view(group));
            }
        }
        if views.is_empty() {
            return;
        }
        for view in views {
            let seen = view.update(cx, |view, cx| {
                view.show_line_at_top(line, cx);
                Seen::of(view)
            });
            // The preview does not follow the text that follows it.
            if let Some(doc) = self.doc_mut(id) {
                doc.seen_by_previews.insert(view.entity_id(), seen);
            }
        }
        for other in self.previews_of(&source) {
            if other != *preview {
                other.update(cx, |other, cx| other.reveal_line(line, cx));
            }
        }
    }

    /// A view of a file changed: its previews show the edit, the line at the top of the view, and
    /// where the cursor is.
    pub(crate) fn sync_previews(&mut self, id: DocId, view: EntityId, cx: &mut Context<Self>) {
        let Some(doc) = self.doc(id) else {
            return;
        };
        if doc.preview.is_some() || !is_markdown(doc.language_id) {
            return;
        }
        let previews = self.previews_of(&doc.resource());
        if previews.is_empty() {
            return;
        }
        let Some(seen) = doc
            .views()
            .find(|of| of.entity_id() == view)
            .map(|view| Seen::of(view.read(cx)))
        else {
            return;
        };
        let before = match self.doc_mut(id) {
            Some(doc) => doc.seen_by_previews.insert(view, seen),
            None => return,
        };
        for preview in previews {
            preview.update(cx, |preview, cx| {
                if before.is_some_and(|before| before.version != seen.version) {
                    preview.refresh(cx);
                }
                if let Some(line) = seen.line
                    && before.is_none_or(|before| before.line != seen.line)
                {
                    preview.reveal_line(line, cx);
                }
                if before.is_none_or(|before| before.selected != seen.selected) {
                    preview.select_line(Some(seen.selected), cx);
                }
            });
        }
    }

    /// Other programs changed files: a preview of one that is not open reads it again, and the
    /// images load again.
    pub(crate) fn preview_files_changed(&mut self, changes: &[FileChange], cx: &mut Context<Self>) {
        for doc in &self.documents {
            for preview in doc.panes.iter().filter_map(|pane| pane.content.markdown()) {
                let source = doc.preview_source();
                let open = self.doc_of(&source).is_some();
                preview.update(cx, |preview, cx| {
                    for change in changes {
                        if !open && source == Resource::File(change.path.clone()) {
                            preview.refresh(cx);
                        }
                        preview.file_changed(&change.path, cx);
                    }
                });
            }
        }
    }

    /// The explorer moved a file or a folder: the previews of what was in it show it where it is.
    pub(crate) fn previews_moved(
        &mut self,
        from: &Path,
        to: &Path,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        for doc in &mut self.documents {
            if let Some(tab) = &mut doc.preview
                && let Resource::File(path) = &tab.source
                && let Some(rest) = backend::relative(from, path)
            {
                let path = if rest.as_os_str().is_empty() {
                    to.to_owned()
                } else {
                    to.join(rest)
                };
                tab.source = Resource::File(path);
            }
        }
        let previews: Vec<_> = self
            .documents
            .iter()
            .filter(|doc| match doc.preview_source() {
                Resource::File(path) => backend::relative(to, &path).is_some(),
                Resource::Untitled(_) => false,
            })
            .flat_map(|doc| doc.panes.iter().map(|pane| (pane, doc.preview_source())))
            .filter_map(|(pane, source)| Some((pane.content.markdown()?.clone(), source)))
            .collect();
        for (preview, source) in previews {
            self.feed_preview(&preview, &source, window, cx);
        }
    }

    /// The previews of a file show its text as it is now, in views that are new to them.
    pub(crate) fn feed_previews_of(
        &mut self,
        source: &Resource,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        for preview in self.previews_of(source) {
            self.feed_preview(&preview, source, window, cx);
        }
        self.previews_saw(source, cx);
    }

    /// A file was saved under another name. Its previews find its images there. A locked preview
    /// of a file that had no name goes with it; that of another file shows what is on disk.
    pub(crate) fn previews_saved_as(
        &mut self,
        old: &Resource,
        new: &Resource,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if matches!(old, Resource::Untitled(_)) {
            for tab in self
                .documents
                .iter_mut()
                .filter_map(|doc| doc.preview.as_mut())
            {
                if tab.source == *old {
                    tab.source = new.clone();
                }
            }
        } else {
            self.feed_previews_of(old, window, cx);
        }
        self.feed_previews_of(new, window, cx);
    }

    /// `update`: the preview shows this file from now on, with this line at the top.
    pub(crate) fn update_preview(
        &mut self,
        id: DocId,
        source: Resource,
        line: Option<f64>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(doc) = self.doc_mut(id) else {
            return;
        };
        let Some(PaneContent::Markdown(preview)) = doc.pane_in(doc.group).cloned() else {
            return;
        };
        let Some(tab) = &mut doc.preview else {
            return;
        };
        let other = tab.source != source;
        tab.source = source.clone();
        if other {
            preview.update(cx, |preview, cx| preview.scroll_to_top(cx));
            self.feed_preview(&preview, &source, window, cx);
        }
        self.previews_saw(&source, cx);
        if let Some(line) = line {
            preview.update(cx, |preview, cx| preview.reveal_line(line, cx));
        }
        self.update_title(window, cx);
        cx.notify();
    }

    /// Shows a heading or an anchor in the preview of a tab.
    fn reveal_in_preview(&self, id: DocId, fragment: Option<String>, cx: &mut Context<Self>) {
        let pane = self.doc(id).and_then(|doc| {
            doc.pane_in(self.editors.active_group)
                .or_else(|| doc.pane_in(doc.group))
        });
        if let (Some(PaneContent::Markdown(preview)), Some(fragment)) = (pane, fragment) {
            preview.update(cx, |preview, cx| preview.reveal_id(fragment, cx));
        }
    }

    /// The previews of a file know where its views are now.
    fn previews_saw(&mut self, source: &Resource, cx: &mut Context<Self>) {
        let Some(id) = self.doc_of(source).map(|doc| doc.id) else {
            return;
        };
        let Some(doc) = self.doc_mut(id) else {
            return;
        };
        doc.seen_by_previews = doc
            .views()
            .map(|view| (view.entity_id(), Seen::of(view.read(cx))))
            .collect();
        let selected = Seen::of(doc.view.read(cx)).selected;
        for preview in self.previews_of(source) {
            preview.update(cx, |preview, cx| preview.select_line(Some(selected), cx));
        }
    }

    /// The open file with this name.
    pub(crate) fn doc_of(&self, source: &Resource) -> Option<&Document> {
        self.documents
            .iter()
            .find(|doc| doc.preview.is_none() && doc.resource() == *source)
    }

    /// Gives a preview its text: that of the open file, with its unsaved changes, or what is on
    /// disk.
    pub(crate) fn feed_preview(
        &mut self,
        preview: &Entity<MarkdownPreview>,
        source: &Resource,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let root = self
            .workspace
            .as_ref()
            .map(|workspace| workspace.folder.clone());
        let path = match source {
            Resource::File(path) => Some(path.clone()),
            Resource::Untitled(_) => None,
        };
        let text = self
            .doc_of(source)
            .map(|doc| doc.view.read(cx).editor.buffer().clone());
        preview.update(cx, |preview, cx| {
            preview.set_document(path.clone(), root, cx);
            if let Some(text) = text.clone() {
                preview.set_text(text, cx);
            }
        });
        let (None, Some(path)) = (text, path) else {
            return;
        };
        let weak = preview.downgrade();
        let reading = cx.spawn_in(window, async move |shell, cx| {
            let loaded = load(&shell, &path, false, cx).await;
            // Fails only when the preview is gone.
            let _ = weak.update(cx, |preview, cx| match loaded {
                Ok(loaded) => preview.set_text(loaded.into_buffer(), cx),
                Err(_) => preview.not_found(&path, cx),
            });
        });
        preview.update(cx, |preview, _| preview.wait_for(reading));
    }

    /// A Markdown file got the keyboard: the previews that follow show it.
    pub(crate) fn previews_follow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let source = match self.active_text_doc() {
            Some(doc) if is_markdown(doc.language_id) => doc.resource(),
            _ => return,
        };
        let line = self
            .active_view()
            .and_then(|view| view.read(cx).visible_line());
        let following: Vec<DocId> = self
            .documents
            .iter()
            .filter(|doc| {
                doc.preview
                    .as_ref()
                    .is_some_and(|tab| !tab.locked && tab.source != source)
            })
            .map(|doc| doc.id)
            .collect();
        for id in following {
            self.update_preview(id, source.clone(), line, window, cx);
        }
    }

    /// The previews in the group of this one that show the same: they close, as after a move.
    pub(crate) fn close_redundant_previews(
        &mut self,
        id: DocId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(doc) = self.doc(id) else {
            return;
        };
        let (group, Some(tab)) = (doc.group, doc.preview.clone()) else {
            return;
        };
        while let Some(other) = self.matching_preview(group, &tab, Some(id)) {
            self.remove_from_group(group, other, window, cx);
        }
    }

    /// `markdown.showSource`: the file of the active preview, in the group it was in.
    pub fn show_source(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (group, Some(id)) = self.command_target() else {
            return;
        };
        let Some(doc) = self.doc(id) else {
            return;
        };
        let (source, group) = match &doc.preview {
            Some(tab) => (tab.source.clone(), tab.source_group),
            None if doc.pane_in(group).is_some() => (doc.resource(), group),
            None => return,
        };
        self.open_source(&source, group, None, window, cx);
    }

    /// Shows the text of a file in a group, or in the active one when that is gone, with the
    /// cursor at the start of a line when there is one.
    pub(crate) fn open_source(
        &mut self,
        source: &Resource,
        group: GroupId,
        line: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let selection = line.map(|line| {
            let start = Position::new(line + 1, 1);
            Selection::new(start, start)
        });
        let group = if self.editors.group(group).is_some() {
            group
        } else {
            self.editors.active_group
        };
        if let Some(id) = self.doc_of(source).map(|doc| doc.id) {
            self.show_as_text(group, id, cx);
            self.activate_editor_in(group, id, true, window, cx);
            if let (Some(selection), Some(view)) = (selection, self.active_view()) {
                view.update(cx, |view, cx| select_in(view, selection, cx));
            }
            return;
        }
        if let Resource::File(path) = source.clone() {
            self.focus_group(group, window, cx);
            self.open_file_selecting(path, selection, true, false, true, window, cx);
        }
    }
}

/// A link of the preview in the tab `from` leads to a file: a Markdown file shows in the preview,
/// another one in an editor.
async fn open_linked_file(
    shell: &WeakEntity<Shell>,
    from: DocId,
    path: PathBuf,
    fragment: Option<String>,
    cx: &mut AsyncWindowContext,
) {
    let in_place = shell.update_in(cx, |shell, window, cx| {
        let options = &shell.settings.markdown_preview;
        let in_preview = options.open_links_in_preview && is_markdown_file(&path);
        let beside = options.open_links_beside;
        if in_preview && shell.doc(from).is_some_and(|doc| doc.preview.is_some()) {
            // `update`, also when it is the file it shows.
            shell.update_preview(from, Resource::File(path.clone()), None, window, cx);
            shell.reveal_in_preview(from, fragment.clone(), cx);
            return None;
        }
        if !in_preview {
            // Where its text shows already, or by `markdown.links.openLocation`.
            let shown = shell.doc_by_path(&path).and_then(|id| {
                let doc = shell.doc(id)?;
                shell.editors.ids().into_iter().find(|group| {
                    let has = shell
                        .editors
                        .group(*group)
                        .is_some_and(|group| group.model.contains(&id));
                    has && doc.pane_in(*group).is_none()
                })
            });
            let group = match shown {
                Some(group) => group,
                None if beside => shell.side_group(),
                None => shell.editors.active_group,
            };
            shell.editors.activate_group(group);
        }
        shell.open_pinned = Some(false);
        Some(in_preview)
    });
    let Ok(Some(in_preview)) = in_place else {
        return;
    };
    crate::files::open(shell, path.clone(), false, cx).await;
    // Fails only when the window is gone.
    let _ = shell.update_in(cx, |shell, window, cx| {
        shell.open_pinned = None;
        let Some(id) = shell.doc_by_path(&path) else {
            return;
        };
        if in_preview {
            let group = shell.editors.active_group;
            shell.show_as_preview(group, id, None, window, cx);
            shell.reveal_in_preview(id, fragment, cx);
            shell.focus_active_editor(window, cx);
            return;
        }
        let (Some(fragment), Some(view)) = (fragment, shell.active_view()) else {
            return;
        };
        let selection = links::selection_of(&fragment).or_else(|| {
            // A heading of the file.
            let blocks = is_markdown_file(&path).then(|| {
                let text = view.read(cx).editor.buffer().text();
                markdown::parse(&text, &markdown::Options::default())
            });
            let start = Position::new(markdown::line_of_id(&blocks?, &fragment)? + 1, 1);
            Some(Selection::new(start, start))
        });
        if let Some(selection) = selection {
            view.update(cx, |view, cx| select_in(view, selection, cx));
        }
    });
}

#[cfg(test)]
mod tests;
