//! What shows in place of a file's text in a tab: a preview of it. VS Code's web view and custom
//! editors (`src/vs/workbench/contrib/webviewPanel` and `customEditor`, MIT, Copyright (c)
//! Microsoft Corporation). The text stays behind it, with its cursor and its unsaved changes.

use gpui::{
    AnyElement, App, Context, Entity, EntityId, FocusHandle, Focusable, IntoElement, Subscription,
    Window,
};

use super::part::{DocId, GroupId};
use crate::files::Document;
use crate::image_viewer::ImageViewer;
use crate::markdown_preview::MarkdownPreview;
use crate::shell::Shell;

/// A preview in the tab of a file, in one group.
pub struct Pane {
    pub group: GroupId,
    pub content: PaneContent,
    /// The window follows its events and its focus.
    pub(crate) _subscriptions: Vec<Subscription>,
}

#[derive(Clone)]
pub enum PaneContent {
    Markdown(Entity<MarkdownPreview>),
    Image(Entity<ImageViewer>),
}

impl PaneContent {
    pub fn markdown(&self) -> Option<&Entity<MarkdownPreview>> {
        match self {
            PaneContent::Markdown(preview) => Some(preview),
            PaneContent::Image(_) => None,
        }
    }

    pub fn image(&self) -> Option<&Entity<ImageViewer>> {
        match self {
            PaneContent::Image(viewer) => Some(viewer),
            PaneContent::Markdown(_) => None,
        }
    }

    pub fn focus(&self, cx: &App) -> FocusHandle {
        match self {
            PaneContent::Markdown(preview) => preview.focus_handle(cx),
            PaneContent::Image(viewer) => viewer.focus_handle(cx),
        }
    }

    pub fn entity_id(&self) -> EntityId {
        match self {
            PaneContent::Markdown(preview) => preview.entity_id(),
            PaneContent::Image(viewer) => viewer.entity_id(),
        }
    }

    pub fn element(&self) -> AnyElement {
        match self {
            PaneContent::Markdown(preview) => preview.clone().into_any_element(),
            PaneContent::Image(viewer) => viewer.clone().into_any_element(),
        }
    }
}

impl Document {
    /// The preview that shows in a group in place of the text.
    pub fn pane_in(&self, group: GroupId) -> Option<&PaneContent> {
        self.panes
            .iter()
            .find(|pane| pane.group == group)
            .map(|pane| &pane.content)
    }

    /// Whether it can be open in only one group: `EditorInputCapabilities.Singleton`.
    pub fn is_singleton(&self) -> bool {
        self.preview.is_some()
    }
}

impl Shell {
    /// The preview that a group shows.
    pub fn group_pane(&self, group: GroupId) -> Option<&PaneContent> {
        let id = *self.editors.group(group)?.model.active()?;
        self.doc(id)?.pane_in(group)
    }

    /// The preview that the active group shows.
    pub fn active_pane(&self) -> Option<&PaneContent> {
        self.group_pane(self.editors.active_group)
    }

    /// The file in the active tab, when its text shows.
    pub fn active_text_doc(&self) -> Option<&Document> {
        self.active_doc().filter(|_| self.active_pane().is_none())
    }

    /// Follows the focus of a preview: its group becomes the active one.
    pub(crate) fn follow_pane(
        &self,
        id: DocId,
        content: &PaneContent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Subscription {
        let entity = content.entity_id();
        cx.on_focus_in(&content.focus(cx), window, move |shell, window, cx| {
            let group = shell.doc(id).and_then(|doc| {
                doc.panes
                    .iter()
                    .find(|pane| pane.content.entity_id() == entity)
                    .map(|pane| pane.group)
            });
            if let Some(group) = group {
                shell.group_focused(group, window, cx);
            }
        })
    }

    /// Whether what a file's tab shows in a group has the keyboard.
    pub(crate) fn editor_has_focus(
        &self,
        id: DocId,
        group: GroupId,
        window: &Window,
        cx: &App,
    ) -> bool {
        let Some(doc) = self.doc(id) else {
            return false;
        };
        let focus = match doc.pane_in(group) {
            Some(pane) => Some(pane.focus(cx)),
            None => doc.view_in(group).map(|view| view.focus_handle(cx)),
        };
        focus.is_some_and(|focus| focus.contains_focused(window, cx))
    }
}
