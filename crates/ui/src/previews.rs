//! Markdown previews in tabs, as VS Code 1.150.0's
//! `extensions/markdown-language-features/src/preview/previewManager.ts` and `preview.ts` keep
//! them, with the commands of `src/commands` (MIT, Copyright (c) Microsoft Corporation). A
//! preview follows the Markdown file that is edited last; a group has at most one of those.

use std::path::{Path, PathBuf};

use gpui::{AppContext, Context, Entity, Window};
use state::Resource;

use crate::editors::group_model::OpenOptions;
use crate::editors::panes::{Pane, PaneContent};
use crate::editors::part::{DocId, GroupId};
use crate::file_icons;
use crate::files::{Document, Loaded, load, open};
use crate::markdown_preview::{MarkdownPreview, PreviewEvent};
use crate::shell::Shell;
use buffer::Eol;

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

/// `markdownLanguageIds`
pub fn is_markdown(language_id: &str) -> bool {
    matches!(
        language_id,
        "markdown" | "prompt" | "instructions" | "chatagent" | "skill"
    )
}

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
        if doc.pane_in(group).is_some() {
            self.show_source(window, cx);
            return;
        }
        let source = doc.resource();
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
        let id = match self.matching_preview(group, &tab, None) {
            Some(id) => id,
            None => self.new_preview(group, tab, window, cx),
        };
        self.activate_editor_in(group, id, true, window, cx);
        self.update_preview(id, source, window, cx);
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
        let source = tab.source.clone();
        // The text behind it stays empty.
        let id = self.new_document(None, Loaded::new("", Eol::Lf), window, cx);
        let pane = self.markdown_pane(id, group, window, cx);
        let PaneContent::Markdown(preview) = pane.content.clone();
        if let Some(doc) = self.doc_mut(id) {
            // Not a file that was never saved: it takes none of their names.
            doc.untitled = String::new();
            doc.group = group;
            doc.preview = Some(tab);
            doc.panes.push(pane);
        }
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
        self.feed_preview(&preview, &source, window, cx);
        id
    }

    /// A Markdown preview for a file's tab.
    pub(crate) fn markdown_pane(
        &mut self,
        id: DocId,
        group: GroupId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Pane {
        let options = self.settings.markdown_preview.clone();
        let editor = self.settings.editor.clone();
        let preview = cx.new(|cx| MarkdownPreview::new(options, &editor, cx));
        let events = cx.subscribe_in(&preview, window, |shell, preview, event, window, cx| {
            shell.preview_event(preview, event, window, cx);
        });
        let content = PaneContent::Markdown(preview);
        let focus = self.follow_pane(id, &content, window, cx);
        Pane {
            group,
            content,
            _subscriptions: vec![events, focus],
        }
    }

    fn preview_event(
        &mut self,
        _preview: &Entity<MarkdownPreview>,
        event: &PreviewEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            PreviewEvent::OpenLink(href) => {
                if href.starts_with("https:") || href.starts_with("http:") {
                    cx.open_url(href);
                }
            }
        }
    }

    /// `update`: the preview shows this file from now on.
    pub(crate) fn update_preview(
        &mut self,
        id: DocId,
        source: Resource,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(doc) = self.doc_mut(id) else {
            return;
        };
        let Some(tab) = &mut doc.preview else {
            return;
        };
        if tab.source == source {
            return;
        }
        tab.source = source.clone();
        let Some(PaneContent::Markdown(preview)) = doc.pane_in(doc.group).cloned() else {
            return;
        };
        preview.update(cx, |preview, cx| preview.scroll_to_top(cx));
        self.feed_preview(&preview, &source, window, cx);
        self.update_title(window, cx);
        cx.notify();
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
        cx.spawn_in(window, async move |shell, cx| {
            let loaded = load(&shell, &path, false, cx).await;
            // Fails only when the preview is gone.
            let _ = weak.update(cx, |preview, cx| match loaded {
                Ok(loaded) => preview.set_text(loaded.into_buffer(), cx),
                Err(_) => preview.not_found(&path, cx),
            });
        })
        .detach();
    }

    /// A Markdown file got the keyboard: the previews that follow show it.
    pub(crate) fn previews_follow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let source = match self.active_text_doc() {
            Some(doc) if is_markdown(doc.language_id) => doc.resource(),
            _ => return,
        };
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
            self.update_preview(id, source.clone(), window, cx);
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
        self.open_source(&source, group, window, cx);
    }

    /// Shows the text of a file in a group, or in the active one when that is gone.
    pub(crate) fn open_source(
        &mut self,
        source: &Resource,
        group: GroupId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let group = if self.editors.group(group).is_some() {
            group
        } else {
            self.editors.active_group
        };
        if let Some(id) = self.doc_of(source).map(|doc| doc.id) {
            self.activate_editor_in(group, id, true, window, cx);
            return;
        }
        if let Resource::File(path) = source.clone() {
            self.focus_group(group, window, cx);
            self.start(window, cx, async move |shell, cx| {
                open(&shell, path, false, cx).await;
            });
        }
    }
}

#[cfg(test)]
mod tests;
