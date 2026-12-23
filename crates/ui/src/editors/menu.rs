//! The context menu of a tab and the actions beside the tabs, with the items of VS Code
//! 1.150.0's `MenuId.EditorTitleContext` and `MenuId.EditorTitle` (`editor.contribution.ts`,
//! `fileActions.contribution.ts` and its `electron-browser` part), in their groups, sorted as
//! `menuService.ts` sorts groups. The items of a tab's menu work on that tab, which need not be
//! the one shown, and those of the actions on their group. Not here: Reopen Editor With, Share,
//! Split & Move, the new window items, Show Opened Editors, Lock Group and Configure Editors.
//! (MIT, Copyright (c) Microsoft Corporation.)

use gpui::{Context, Pixels, Point, Window};
use settings::Value;

use super::grid::Direction;
use super::part::{DocId, GroupId};
use crate::context_menu::{MenuItem, entries};
use crate::editors::panes::PaneContent;
use crate::files::Document;
use crate::icons;
use crate::image_previews::is_svg_file;
use crate::keymap;
use crate::previews::is_markdown;
use crate::shell::Shell;
use crate::tab_bar::TitleAction;
use crate::workspace::MenuOwner;

/// `REVEAL_IN_OS_LABEL`
const REVEAL_LABEL: &str = if cfg!(windows) {
    "Reveal in File Explorer"
} else if cfg!(target_os = "macos") {
    "Reveal in Finder"
} else {
    "Open Containing Folder"
};

impl Shell {
    /// The group and the editor a command works on: those of the menu it was picked in, else the
    /// active ones.
    pub(crate) fn command_target(&self) -> (GroupId, Option<DocId>) {
        match self.editors.menu_editor {
            Some(target) => target,
            None => (self.editors.active_group, self.active_doc_id()),
        }
    }

    /// The file a command works on.
    pub(crate) fn command_doc(&self) -> Option<&Document> {
        self.doc(self.command_target().1?)
    }

    pub(crate) fn menu_item(
        &self,
        label: &str,
        command: &'static str,
        cx: &Context<Self>,
    ) -> MenuItem {
        MenuItem {
            label: label.to_owned().into(),
            command,
            keys: keymap::label_for(command, &[self.key_context(cx)], cx).map(Into::into),
            enabled: true,
            checked: false,
        }
    }

    /// A right-click on a tab.
    pub(crate) fn open_tab_menu(
        &mut self,
        group: GroupId,
        id: DocId,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(model) = self.editors.group(group).map(|group| &group.model) else {
            return;
        };
        let Some(doc) = self.doc(id) else {
            return;
        };
        let item = |label: &str, command: &'static str| self.menu_item(label, command, cx);
        let disabled = |mut item: MenuItem, off: bool| {
            item.enabled = !off;
            item
        };
        let count = model.count();
        let last = model.index_of(&id) == Some(count.saturating_sub(1));
        let pinned = model.is_pinned(&id);
        let sticky = model.is_sticky(&id);
        let mut close = vec![
            item("Close", "workbench.action.closeActiveEditor"),
            disabled(
                item("Close Others", "workbench.action.closeOtherEditors"),
                count == 1,
            ),
        ];
        if self.tab_options().show_tabs == settings::ShowTabs::Multiple {
            let right = item(
                "Close to the Right",
                "workbench.action.closeEditorsToTheRight",
            );
            close.push(disabled(right, last));
        }
        close.push(item(
            "Close Saved",
            "workbench.action.closeUnmodifiedEditors",
        ));
        close.push(item("Close All", "workbench.action.closeEditorsInGroup"));
        let mut save = Vec::new();
        if doc.is_dirty(cx) {
            save.push(item("Save", "workbench.action.files.save"));
            save.push(item("Save As...", "workbench.action.files.saveAs"));
        }
        let mut copy = Vec::new();
        let mut files = Vec::new();
        if doc.path.is_some() {
            copy.push(item("Copy Path", "copyFilePath"));
            copy.push(item("Copy Relative Path", "copyRelativeFilePath"));
            files.push(item(REVEAL_LABEL, "revealFileInOS"));
            files.push(item("Reveal in Explorer View", "revealInExplorer"));
        }
        let mut open = Vec::new();
        if doc.preview.is_none() && is_markdown(doc.language_id) {
            open.push(item("Open Preview", "markdown.showPreview"));
        }
        let mut preview = Vec::new();
        if self.settings.editors.enable_preview {
            preview.push(disabled(
                item("Keep Open", "workbench.action.keepEditor"),
                pinned,
            ));
        }
        preview.push(if sticky {
            item("Unpin", "workbench.action.unpinEditor")
        } else {
            item("Pin", "workbench.action.pinEditor")
        });
        let split = vec![match self.side_by_side() {
            Direction::Down => item("Split Down", "workbench.action.splitEditor"),
            _ => item("Split Right", "workbench.action.splitEditor"),
        }];
        let entries = entries(vec![close, save, copy, open, files, preview, split]);
        self.editors.menu_editor = Some((group, Some(id)));
        self.show_context_menu(entries, position, MenuOwner::Editors, window, cx);
    }

    /// The actions of a group's active editor, beside its tabs.
    pub(crate) fn title_actions(&self, group: GroupId) -> Vec<TitleAction> {
        let doc = self
            .editors
            .group(group)
            .and_then(|group| self.doc(*group.model.active()?));
        let Some(doc) = doc else {
            return Vec::new();
        };
        if doc.preview.is_some() {
            return vec![TitleAction {
                command: "markdown.showSource",
                alt: None,
                icon: icons::FILE_CODE,
            }];
        }
        if doc.path.as_deref().is_some_and(is_svg_file) {
            let (command, icon) = match doc.pane_in(group) {
                Some(_) => ("imagePreview.reopenAsText", icons::FILE_CODE),
                None => ("imagePreview.reopenAsPreview", icons::EYE),
            };
            return vec![TitleAction {
                command,
                alt: None,
                icon,
            }];
        }
        if !is_markdown(doc.language_id) {
            return Vec::new();
        }
        if doc.pane_in(group).is_some() {
            return vec![TitleAction {
                command: "markdown.reopenAsSource",
                alt: None,
                icon: icons::FILE_CODE,
            }];
        }
        vec![
            TitleAction {
                command: "markdown.showPreviewToSide",
                alt: Some("markdown.showPreview"),
                icon: icons::BOOK_OPEN,
            },
            TitleAction {
                command: "markdown.reopenAsPreview",
                alt: None,
                icon: icons::EYE,
            },
        ]
    }

    /// A click on the More Actions of a group.
    pub(crate) fn open_title_menu(
        &mut self,
        group: GroupId,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let item = |label: &str, command: &'static str| self.menu_item(label, command, cx);
        let close = vec![
            item("Close All", "workbench.action.closeEditorsInGroup"),
            item("Close Saved", "workbench.action.closeUnmodifiedEditors"),
        ];
        let mut preview = item(
            "Enable Preview Editors",
            "workbench.action.toggleKeepEditors",
        );
        preview.checked = self.settings.editors.enable_preview;
        let mut operations = Vec::new();
        if self.editors.grid.maximized().is_some() {
            operations.push(item(
                "Unmaximize Group",
                "workbench.action.toggleMaximizeEditorGroup",
            ));
        } else if self.editors.groups.len() > 1 {
            operations.push(item(
                "Maximize Group",
                "workbench.action.toggleMaximizeEditorGroup",
            ));
        }
        let mut markdown = Vec::new();
        if matches!(self.group_pane(group), Some(PaneContent::Markdown(_))) {
            markdown.push(item("Refresh Preview", "markdown.preview.refresh"));
            markdown.push(item(
                "Toggle Preview Locking",
                "markdown.preview.toggleLock",
            ));
        }
        let entries = entries(vec![markdown, close, vec![preview], operations]);
        let active = self
            .editors
            .group(group)
            .and_then(|group| group.model.active().copied());
        self.editors.menu_editor = Some((group, active));
        self.show_context_menu(entries, position, MenuOwner::Editors, window, cx);
    }

    /// `workbench.action.closeOtherEditors`: the tabs of the group but this one, and the pinned.
    pub fn close_other_editors(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (group, Some(id)) = self.command_target() else {
            return;
        };
        let ids: Vec<DocId> = self
            .unpinned_editors(group)
            .into_iter()
            .filter(|other| *other != id)
            .collect();
        self.close_editors(group, ids, window, cx);
    }

    /// `workbench.action.closeEditorsToTheRight`: the tabs after this one, but the pinned.
    pub fn close_editors_to_the_right(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (group, Some(id)) = self.command_target() else {
            return;
        };
        let Some(model) = self.editors.group(group).map(|group| &group.model) else {
            return;
        };
        let Some(at) = model.index_of(&id) else {
            return;
        };
        let ids: Vec<DocId> = model.editors()[at + 1..]
            .iter()
            .copied()
            .filter(|other| !model.is_sticky(other))
            .collect();
        let shown_goes = model.active().is_some_and(|active| ids.contains(active));
        if shown_goes {
            self.activate_editor_in(group, id, true, window, cx);
        }
        self.close_editors(group, ids, window, cx);
    }

    /// `revealInExplorer`: the explorer shows the file, selected, and has the keyboard.
    pub fn reveal_in_explorer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(path) = self.command_doc().and_then(|doc| doc.path.clone()) else {
            return;
        };
        self.show_explorer(window, cx);
        self.explorer
            .update(cx, |explorer, cx| explorer.reveal_file(&path, cx));
    }

    /// `workbench.action.toggleKeepEditors`: `workbench.editor.enablePreview` in the user's
    /// settings.
    pub fn toggle_keep_editors(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let enabled = !self.settings.editors.enable_preview;
        self.set_user_setting(
            "workbench.editor.enablePreview",
            Value::Bool(enabled),
            window,
            cx,
        );
    }
}
