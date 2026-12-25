//! The main window's root view: the workbench regions. Only the editor area has content so far.
//! `files.rs` opens and saves what is in it.

use std::rc::Rc;
use std::sync::Arc;

use backend::Backend;
use gpui::{
    App, Context, Entity, FocusHandle, IntoElement, Render, SharedString, Task, Window, div,
    prelude::*, rgba,
};
use settings::{
    ActivityBarLocation, NotificationsPosition, PanelLocation, Settings, SideBarLocation,
};
use state::{
    Backups, CommandHistory, EditorHistory, LayoutState, PanelPosition, RecentlyOpened,
    SideBarView, StateStore,
};

use crate::active_theme;
use crate::activity_bar::{self, ActivityItem};
use crate::context_menu::ContextMenu;
use crate::editors::group_model::ModelOptions;
use crate::editors::panes::PaneContent;
use crate::editors::part::{DocId, EditorPart, GroupId};
use crate::explorer::{Explorer, ExplorerEvent};
use crate::files::Document;
use crate::go_to_file::FileSearch;
use crate::icons;
use crate::keymap::{self, RunCommand};
use crate::layout::{
    LayoutInput, PanelInput, SashTarget, Side, default_panel_size, default_side_bar_width,
};
use crate::markdown_preview::{MarkdownPreview, MenuImage};
use crate::notifications::model::{ItemId, Notification};
use crate::notifications::{Notifications, NotificationsEvent};
use crate::panel::{self, PanelAction};
use crate::parts;
use crate::previews::PREVIEW_EDITOR;
use crate::quick_access::{Closing, QuickInput};
use crate::sashes::SashDrag;
use crate::search_view::SearchView;
use crate::tab_bar::TabHover;
use crate::title_bar;
use crate::user_files::UserFiles;
use crate::workspace::MenuOwner;
use crate::workspace::Workspace;
use crate::{WINDOW_TITLE, window_state};

/// The commands that work in the open editor with the keyboard anywhere in the window: the ones
/// whose keys have `editorIsOpen` in their when-clause.
const OPEN_EDITOR_COMMANDS: &[&str] = &[
    "actions.find",
    "editor.action.startFindReplaceAction",
    "editor.action.toggleWordWrap",
];

pub struct Shell {
    pub backend: Arc<dyn Backend>,
    pub settings: Settings,
    /// Where the settings come from. `None` without a user data folder: they are the defaults then.
    pub user_files: Option<UserFiles>,
    /// Where the placement of the window is kept.
    pub store: Option<Rc<StateStore>>,
    /// The files open in the window, in the order they were opened.
    pub documents: Vec<Document>,
    /// The groups of tabs that show them.
    pub editors: EditorPart,
    /// The id of the next file opened.
    pub next_doc: DocId,
    /// Where the mouse is over the tabs.
    pub tab_hover: TabHover,
    pub title: SharedString,
    /// The work that was started last. It waits for what was started before it.
    pub last_work: Option<Task<()>>,
    /// How much work has not finished.
    pub running: usize,
    /// The question whether the window may close was asked, or waits for other work.
    pub closing: bool,
    /// The window closes: what is unsaved was saved, backed up or given up.
    pub closed: bool,
    /// Where unsaved text is backed up. `None` without a user data folder of this app's own.
    pub backups: Option<Backups>,
    /// The user data folder, when backups are kept in it.
    pub user_data_dir: Option<std::path::PathBuf>,
    /// The editors kept of the folder, while there was no connection to open them again.
    pub unrestored: Option<state::EditorsState>,
    /// How often the settings of the folder were asked for.
    pub settings_reads: u64,
    /// The folder open in the window.
    pub workspace: Option<Workspace>,
    /// Whether the next file shown takes the keyboard: not when it was clicked in the explorer.
    pub editor_takes_focus: bool,
    /// Whether the next file shown keeps its tab, when quick open says: otherwise a file that
    /// takes the keyboard keeps it.
    pub open_pinned: Option<bool>,
    /// The folder's files, for Go to File.
    pub file_search: FileSearch,
    /// The files shown in editors, the last first: VS Code's `history.entries`.
    pub editor_history: EditorHistory,
    /// The text Go to File had, for `workbench.quickOpen.preserveInput`.
    pub last_quick_open: String,
    /// The commands run from the command palette, the last first: `commandPalette.mru`.
    pub command_history: CommandHistory,
    /// The text after `>`, for `workbench.commandPalette.preserveInput`.
    pub last_command_palette: String,
    /// File > Open Recent's folders and files: `history.recentlyOpenedPathsList`.
    pub recently_opened: RecentlyOpened,
    /// The editors that were active, the last first, as VS Code's `EditorsObserver` keeps them.
    pub editor_mru: Vec<(GroupId, DocId)>,
    /// Has the focus when no editor is open, so that keys work.
    pub focus: FocusHandle,
    /// The workspace folder, in the side bar.
    pub explorer: Entity<Explorer>,
    /// The Search view, in the side bar in the explorer's place.
    pub search_view: Entity<SearchView>,
    /// What is shown, where and how big.
    pub layout: LayoutState,
    /// The window is full screen, as it was at the last frame: `isFullscreen`.
    pub full_screen: bool,
    /// The window opens full screen: Windows makes it so only after the window is built, so
    /// until then `is_fullscreen` does not say it.
    pub opens_full_screen: bool,
    /// The window has started: until then its settings are not changes to zen mode's.
    pub(crate) zen_mode_restored: bool,
    /// The panel is in the editor's place.
    pub panel_maximized: bool,
    /// The sash that is dragged.
    pub sash_drag: Option<SashDrag>,
    /// The sash the mouse has stayed on, and the wait before it shows.
    pub sash_hover: Option<SashTarget>,
    pub sash_hover_task: Option<Task<()>>,
    /// The explorer's context menu, while it is open.
    pub context_menu: Option<(Entity<ContextMenu>, gpui::Subscription)>,
    /// The image of a Markdown preview that the open menu is of.
    pub(crate) menu_image: Option<(Entity<MarkdownPreview>, MenuImage)>,
    /// The quick pick that is open, and the one that fades out.
    pub quick_input: Option<QuickInput>,
    pub quick_closing: Option<Closing>,
    /// How many picks were opened: each animates anew.
    pub quick_opened: usize,
    /// The notifications, shown as toasts.
    pub notifications: Entity<Notifications>,
}

impl Shell {
    pub fn new(
        backend: Arc<dyn Backend>,
        store: Option<Rc<StateStore>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        // The title bar dims when the window loses focus, and swaps the maximize glyph for the
        // restore glyph while maximized.
        cx.observe_window_activation(window, |shell, window, cx| {
            keymap::cancel_pending(cx);
            // Another program can have changed them.
            if window.is_window_active() {
                shell.reload_user_files(window, cx);
            } else {
                shell.window_deactivated(window, cx);
            }
            cx.notify();
        })
        .detach();
        cx.observe_window_bounds(window, |_, _, cx| cx.notify())
            .detach();
        let shell = cx.weak_entity();
        window.on_window_should_close(cx, move |window, cx| {
            let close = shell.update(cx, |shell, cx| {
                let close = shell.may_close(window, cx);
                if close {
                    shell.save_placement(window, cx);
                }
                close
            });
            close.unwrap_or(true)
        });
        // Windows ends the session with the window open.
        cx.on_app_quit(|shell, cx| {
            shell.save_layout();
            shell.save_workspace_state(cx);
            shell.back_up_now(cx);
            async {}
        })
        .detach();
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let explorer = cx.new(|cx| Explorer::new(backend.clone(), cx));
        cx.subscribe_in(
            &explorer,
            window,
            |shell, _, event, window, cx| match event {
                ExplorerEvent::OpenFile { path, focus_editor } => {
                    shell.open_from_explorer(path.clone(), *focus_editor, window, cx)
                }
                ExplorerEvent::OpenFolder => shell.choose_folder(window, cx),
                ExplorerEvent::Changed(changes) => shell.files_changed(changes, window, cx),
                ExplorerEvent::NotRead(folder, error) => shell.folder_not_read(folder, error, cx),
                ExplorerEvent::NotWatched(error) => shell.folder_not_watched(error, cx),
                ExplorerEvent::Moved { from, to } => shell.file_moved(from, to, window, cx),
                ExplorerEvent::Deleted(paths) => shell.files_deleted(paths, window, cx),
                ExplorerEvent::OpenEditor {
                    group,
                    doc,
                    focus_editor,
                } => shell.open_editor_row(*group, *doc, *focus_editor, window, cx),
                ExplorerEvent::CloseEditor { group, doc } => {
                    shell.close_editors(*group, vec![*doc], window, cx)
                }
                ExplorerEvent::UnpinEditor { group, doc } => shell.unpin(*group, *doc, cx),
                ExplorerEvent::CloseGroup(group) => shell.close_group_row(*group, window, cx),
                ExplorerEvent::EditorMenu {
                    group,
                    doc,
                    position,
                } => shell.open_tab_menu(*group, *doc, *position, window, cx),
                ExplorerEvent::Run(id) => {
                    shell.run(id, window, cx);
                }
                ExplorerEvent::ContextMenu { position, entries } => shell.show_context_menu(
                    entries.clone(),
                    *position,
                    MenuOwner::Explorer,
                    window,
                    cx,
                ),
            },
        )
        .detach();
        let command_history = store
            .as_ref()
            .map(|store| {
                store.load_command_history().unwrap_or_else(|err| {
                    eprintln!("could not read the commands used: {err}");
                    CommandHistory::default()
                })
            })
            .unwrap_or_default();
        let recently_opened = store
            .as_ref()
            .map(|store| {
                store.load_recently_opened().unwrap_or_else(|err| {
                    eprintln!("could not read the recently opened: {err}");
                    RecentlyOpened::default()
                })
            })
            .unwrap_or_default();
        let layout = store
            .as_ref()
            .map(|store| {
                store.load_layout().unwrap_or_else(|err| {
                    eprintln!("could not read the layout: {err}");
                    LayoutState::default()
                })
            })
            .unwrap_or_default();
        let notifications = cx.new(Notifications::new);
        cx.subscribe_in(&notifications, window, |shell, _, event, window, cx| {
            shell.notification_event(event.clone(), window, cx);
        })
        .detach();
        // Do Not Disturb is the app's, for every window.
        let do_not_disturb = store
            .as_ref()
            .and_then(|store| store.load_do_not_disturb().ok())
            .unwrap_or(false);
        notifications.update(cx, |notifications, cx| {
            notifications.set_do_not_disturb(do_not_disturb, cx)
        });
        // A notification is focused only while the center or a toast has the keyboard.
        let notification_focus = notifications.read(cx).focus.clone();
        cx.on_blur(&notification_focus, window, |shell, window, cx| {
            shell.notifications.update(cx, |notifications, cx| {
                // The window stopped being active: the keyboard comes back here with it.
                if !notifications.focus.is_focused(window) {
                    notifications.forget_focus(cx);
                }
            });
        })
        .detach();
        cx.on_focus(&notification_focus, window, |shell, _, cx| {
            shell.notifications.update(cx, |notifications, cx| {
                notifications.regain_focus(cx);
            });
        })
        .detach();
        // Toasts wait for the window to be active before they start to hide.
        let active = window.is_window_active();
        notifications.update(cx, |notifications, cx| {
            notifications.set_window_active(active, cx)
        });
        cx.observe_window_activation(window, |shell, window, cx| {
            let active = window.is_window_active();
            shell.notifications.update(cx, |notifications, cx| {
                notifications.set_window_active(active, cx);
                // The keyboard went elsewhere meanwhile, which `on_blur` does not tell.
                if active && !notifications.focus.is_focused(window) {
                    notifications.forget_focus(cx);
                }
            });
        })
        .detach();
        let search_view = cx.new(SearchView::new);
        cx.subscribe_in(&search_view, window, |shell, _, event, window, cx| {
            shell.search_view_event(event.clone(), window, cx);
        })
        .detach();
        Self {
            explorer,
            search_view,
            // A panel that was maximized when it was last shown opens so again.
            panel_maximized: !layout.panel_hidden && layout.panel_was_last_maximized,
            layout,
            full_screen: false,
            opens_full_screen: false,
            zen_mode_restored: false,
            sash_drag: None,
            sash_hover: None,
            sash_hover_task: None,
            context_menu: None,
            menu_image: None,
            quick_input: None,
            quick_closing: None,
            quick_opened: 0,
            notifications,
            backend,
            settings: Settings::default(),
            user_files: None,
            store,
            documents: Vec::new(),
            editors: EditorPart::new(ModelOptions::default()),
            next_doc: 0,
            tab_hover: TabHover::default(),
            title: WINDOW_TITLE.into(),
            last_work: None,
            running: 0,
            closing: false,
            closed: false,
            backups: None,
            user_data_dir: None,
            unrestored: None,
            settings_reads: 0,
            workspace: None,
            editor_takes_focus: true,
            open_pinned: None,
            file_search: FileSearch::default(),
            editor_history: EditorHistory::default(),
            last_quick_open: String::new(),
            command_history,
            last_command_palette: String::new(),
            recently_opened,
            editor_mru: Vec::new(),
            focus,
        }
    }

    /// Shows a notification. `None` when it has nothing to show.
    pub fn notify(&mut self, notification: Notification, cx: &mut Context<Self>) -> Option<ItemId> {
        self.notifications
            .update(cx, |notifications, cx| notifications.add(notification, cx))
    }

    fn notification_event(
        &mut self,
        event: NotificationsEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            NotificationsEvent::Run(run) => run(self, window, cx),
            NotificationsEvent::Command(id) => {
                self.run(&id, window, cx);
            }
            NotificationsEvent::OpenUrl(url) => cx.open_url(&url),
            NotificationsEvent::FocusEditor => {
                if self.notifications.read(cx).focus.is_focused(window) {
                    self.focus_active_editor(window, cx);
                }
            }
            NotificationsEvent::Menu(entries, position) => {
                self.show_context_menu(entries, position, MenuOwner::Notifications, window, cx);
            }
        }
    }

    pub fn save_placement(&mut self, window: &Window, cx: &mut Context<Self>) {
        if let Some(store) = &self.store {
            window_state::save(window, cx, store);
        }
        self.save_layout();
        self.save_workspace_state(cx);
    }
}

impl Shell {
    /// What the layout depends on, in a window of this size.
    pub fn layout_input(&self, width: f32, height: f32) -> LayoutInput {
        let workbench = &self.settings.workbench;
        let position = self
            .layout
            .panel_position
            .map_or(workbench.panel_default_location, panel_location);
        let panel_size = if position.is_horizontal() {
            self.layout.panel_height
        } else {
            self.layout.panel_width
        };
        LayoutInput {
            width,
            height,
            // Above or below the side bar is not ported: no bar.
            activity_bar: workbench.activity_bar_location == ActivityBarLocation::Default
                && !self.zen_hides_activity_bar(),
            status_bar: workbench.status_bar_visible && !self.zen_hides_status_bar(),
            side_bar: (!self.layout.side_bar_hidden).then(|| {
                self.layout
                    .side_bar_width
                    .unwrap_or_else(|| default_side_bar_width(width))
            }),
            side_bar_side: match workbench.side_bar_location {
                SideBarLocation::Left => Side::Left,
                SideBarLocation::Right => Side::Right,
            },
            panel: (!self.layout.panel_hidden).then(|| PanelInput {
                position,
                size: panel_size.unwrap_or_else(|| default_panel_size(position, width, height)),
                maximized: self.panel_maximized,
            }),
        }
    }
}

/// The stored position as the setting names it.
pub fn panel_location(position: PanelPosition) -> PanelLocation {
    match position {
        PanelPosition::Left => PanelLocation::Left,
        PanelPosition::Bottom => PanelLocation::Bottom,
        PanelPosition::Top => PanelLocation::Top,
        PanelPosition::Right => PanelLocation::Right,
    }
}

impl Shell {
    /// The window's context for keys: `editorIsOpen`, `activeEditorIsPinned`, the groups', and
    /// whether the notification center or toasts show.
    pub(crate) fn key_context(&self, cx: &App) -> gpui::KeyContext {
        let mut context = gpui::KeyContext::default();
        if self.active_doc().is_some() {
            context.add("editorIsOpen");
        }
        if let Some(doc) = self.active_doc() {
            context.set("resourceLangId", doc.language_id);
            if doc.preview.is_some() {
                context.set("activeWebviewPanelId", "markdown.preview");
            } else if let Some(PaneContent::Markdown(_)) = self.active_pane() {
                context.set("activeCustomEditorId", PREVIEW_EDITOR);
            }
        }
        if self.active_editor_is_pinned() {
            context.add("activeEditorIsPinned");
        }
        self.add_group_context(&mut context);
        if self.editors.history.can_go_back() {
            context.add("canNavigateBack");
        }
        if self.editors.history.can_go_forward() {
            context.add("canNavigateForward");
        }
        if self.layout.editor_centered {
            context.add("isCenteredLayout");
        }
        if self.full_screen {
            context.add("isFullscreen");
        }
        // A context menu has the keyboard: Escape closes it, and not what is behind it.
        if self.context_menu.is_some() {
            return context;
        }
        if self.in_zen_mode() {
            context.add("inZenMode");
        }
        let notifications = self.notifications.read(cx);
        if notifications.center_visible {
            context.add("notificationCenterVisible");
        }
        if notifications.toasts_visible() {
            context.add("notificationToastsVisible");
        }
        context
    }
}

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let was_full_screen = self.full_screen;
        self.full_screen = window.is_fullscreen();
        if was_full_screen && !self.full_screen {
            self.full_screen_left(window, cx);
        }
        let viewport = window.viewport_size();
        let parts = self
            .layout_input(viewport.width.as_f32(), viewport.height.as_f32())
            .layout();

        let colors = active_theme::colors(cx);
        let side = match self.settings.workbench.side_bar_location {
            SideBarLocation::Left => Side::Left,
            SideBarLocation::Right => Side::Right,
        };
        let side_bar_icon = match (self.settings.workbench.side_bar_location, parts.side_bar) {
            (SideBarLocation::Left, Some(_)) => icons::PANEL_LEFT,
            (SideBarLocation::Left, None) => icons::PANEL_LEFT_OFF,
            (SideBarLocation::Right, Some(_)) => icons::PANEL_RIGHT,
            (SideBarLocation::Right, None) => icons::PANEL_RIGHT_OFF,
        };
        let panel_icon = if parts.panel.is_some() {
            icons::PANEL_BOTTOM
        } else {
            icons::PANEL_BOTTOM_OFF
        };
        let mut controls = vec![
            title_bar::layout_control("layout-toggle-side-bar", side_bar_icon, &colors, window)
                .on_click(cx.listener(|shell, _, window, cx| shell.toggle_side_bar(window, cx))),
            title_bar::layout_control("layout-toggle-panel", panel_icon, &colors, window)
                .on_click(cx.listener(|shell, _, window, cx| shell.toggle_panel(window, cx))),
        ];
        // The bell of notifications at the top right (`notificationsCommands.ts`).
        let workbench = &self.settings.workbench;
        if workbench.notifications_position == NotificationsPosition::TopRight
            && workbench.notifications_show_in_title_bar
        {
            controls.push(
                title_bar::layout_control("title-bar-notifications", icons::BELL, &colors, window)
                    .on_click(
                        cx.listener(|shell, _, window, cx| shell.toggle_notifications(window, cx)),
                    ),
            );
        }
        let title_bar = title_bar::title_bar(self.title.clone(), controls, &colors, window);
        let side_bar_shown = parts.side_bar.is_some();
        let view = self.layout.side_bar_view;
        let activity_bar = parts.activity_bar.map(|part| {
            let explorer_active = side_bar_shown && view == SideBarView::Explorer;
            let explorer =
                activity_bar::item(ActivityItem::Explorer, explorer_active, side, &colors)
                    .on_click(cx.listener(|shell, _, window, cx| {
                        shell.click_explorer_item(window, cx);
                    }));
            let search_active = side_bar_shown && view == SideBarView::Search;
            let search = activity_bar::item(ActivityItem::Search, search_active, side, &colors)
                .on_click(cx.listener(|shell, _, window, cx| {
                    shell.click_search_item(window, cx);
                }));
            // VS Code's Manage opens a menu; here it opens the settings.
            let manage = activity_bar::item(ActivityItem::Manage, false, side, &colors)
                .on_click(cx.listener(|shell, _, window, cx| shell.open_settings(window, cx)));
            parts::part(
                &part,
                "activity-bar",
                colors.activity_bar_bg,
                colors.activity_bar_border,
                activity_bar::items(vec![explorer, search], vec![manage]),
            )
        });
        let side_bar = parts.side_bar.map(|part| {
            let content = match view {
                SideBarView::Explorer => self.explorer.clone().into_any_element(),
                SideBarView::Search => self.search_view.clone().into_any_element(),
            };
            parts::part(
                &part,
                "side-bar",
                colors.side_bar_bg,
                colors.side_bar_border,
                content,
            )
        });
        let editor = parts.editor.map(|part| {
            let (width, height) = (part.bounds.width, part.bounds.height);
            let area = self.render_editor_area(width, height, &colors, window, cx);
            parts::part(&part, "editor-area", colors.editor_bg, 0, area)
        });
        let panel = parts.panel.map(|part| {
            let maximized = self.panel_maximized;
            let buttons = vec![
                panel::button(PanelAction::Maximize, maximized, &colors).on_click(
                    cx.listener(|shell, _, window, cx| shell.toggle_maximized_panel(window, cx)),
                ),
                panel::button(PanelAction::Close, maximized, &colors)
                    .on_click(cx.listener(|shell, _, window, cx| shell.close_panel(window, cx))),
            ];
            parts::part(
                &part,
                "panel",
                colors.panel_bg,
                colors.panel_border,
                panel::panel(buttons),
            )
        });
        let status_bar = parts
            .status_bar
            .map(|bounds| self.render_status_bar(bounds, &colors, cx));

        let sashes = self.render_sashes(&parts.sashes, &colors, cx);
        // The toasts sit above the status bar while it shows.
        let status_bar_shown = parts.status_bar.is_some();
        let position = self.settings.workbench.notifications_position;
        let frame = self.notifications.read(cx);
        if frame.status_bar != status_bar_shown || frame.position != position {
            self.notifications.update(cx, |notifications, _| {
                notifications.status_bar = status_bar_shown;
                notifications.position = position;
            });
        }
        let quick_pick = self.render_quick_pick(cx);

        div()
            .key_context(self.key_context(cx))
            .track_focus(&self.focus)
            .on_action(cx.listener(|shell, command: &RunCommand, window, cx| {
                if shell.run(&command.id, window, cx) {
                    return;
                }
                if command.id == "editor.action.clipboardCopyAction"
                    && shell.copy_focused_image(window, cx)
                {
                    return;
                }
                // Ctrl+F and Ctrl+H work in the open editor from anywhere in the window, through
                // `editorIsOpen`. Other commands, such as undo and paste, stay where the keyboard is.
                if !OPEN_EDITOR_COMMANDS.contains(&command.id.as_str()) {
                    return;
                }
                if let Some(view) = shell.active_view() {
                    let (id, args) = (&command.id, &command.args);
                    view.update(cx, |view, cx| view.run(id, args, window, cx));
                }
            }))
            .relative()
            .size_full()
            .bg(rgba(colors.editor_bg))
            .child(title_bar)
            .children(activity_bar)
            .children(side_bar)
            .children(editor)
            .children(panel)
            .children(status_bar)
            .children(sashes)
            .child(self.notifications.clone())
            .children(quick_pick)
            .children(self.context_menu.as_ref().map(|(menu, _)| menu.clone()))
    }
}

#[cfg(test)]
mod tests {
    use gpui::{Bounds, Pixels, TestAppContext, VisualTestContext, point, px, size};

    use super::*;

    fn empty(window: &mut Window, cx: &mut Context<Shell>) -> Shell {
        let backend = Arc::new(backend::LocalBackend);
        Shell::new(backend, None, window, cx)
    }

    fn bounds(cx: &mut VisualTestContext, name: &'static str) -> Bounds<Pixels> {
        cx.debug_bounds(name)
            .unwrap_or_else(|| panic!("no element {name}"))
    }

    fn rect(x: f32, y: f32, width: f32, height: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(x), px(y)), size(px(width), px(height)))
    }

    #[gpui::test]
    fn regions_meet_edge_to_edge_as_in_vs_code(cx: &mut TestAppContext) {
        let (_shell, cx) = cx.add_window_view(empty);
        cx.simulate_resize(size(px(1200.0), px(800.0)));
        cx.run_until_parked();

        // VS Code 1.150.0 at 1200 by 800 without Modern UI: title 35, status 22, the parts edge
        // to edge between them. The panel is hidden at first.
        assert_eq!(bounds(cx, "title-bar"), rect(0.0, 0.0, 1200.0, 35.0));
        assert_eq!(bounds(cx, "activity-bar"), rect(0.0, 35.0, 48.0, 743.0));
        assert_eq!(bounds(cx, "side-bar"), rect(48.0, 35.0, 300.0, 743.0));
        assert_eq!(bounds(cx, "editor-area"), rect(348.0, 35.0, 852.0, 743.0));
        assert!(cx.debug_bounds("panel").is_none());
        assert_eq!(bounds(cx, "status-bar"), rect(0.0, 778.0, 1200.0, 22.0));
    }

    #[gpui::test]
    fn the_activity_bar_has_explorer_at_the_top_and_manage_at_the_bottom(cx: &mut TestAppContext) {
        let (_shell, cx) = cx.add_window_view(empty);
        cx.simulate_resize(size(px(1200.0), px(800.0)));
        cx.run_until_parked();

        // 48 px items edge to edge; the open view's item with a 2 px line at its left.
        assert_eq!(bounds(cx, "activity-explorer"), rect(0.0, 35.0, 48.0, 48.0));
        assert_eq!(
            bounds(cx, "activity-explorer-indicator"),
            rect(0.0, 35.0, 2.0, 48.0)
        );
        assert!(cx.debug_bounds("activity-manage-indicator").is_none());
        assert_eq!(bounds(cx, "activity-manage"), rect(0.0, 730.0, 48.0, 48.0));
    }

    #[gpui::test]
    fn a_shown_panel_shares_the_editors_column(cx: &mut TestAppContext) {
        let (shell, cx) = cx.add_window_view(empty);
        cx.simulate_resize(size(px(1000.0), px(600.0)));
        shell.update(cx, |shell, cx| {
            shell.layout.panel_hidden = false;
            cx.notify();
        });
        cx.run_until_parked();

        // 1000 / 4 = 250 wide; 600 / 3 = 200 high, down to the status bar.
        assert_eq!(bounds(cx, "side-bar").size.width, px(250.0));
        let panel = bounds(cx, "panel");
        assert_eq!(panel.size.height, px(200.0));
        assert_eq!(panel.origin.y + panel.size.height, px(578.0));
        // Its actions at the right of its 35 px title, centered in it.
        let close = bounds(cx, "panel-close");
        assert_eq!(close.size, size(px(22.0), px(22.0)));
        assert_eq!(
            close.origin.x + close.size.width,
            panel.origin.x + panel.size.width - px(4.0)
        );
        assert_eq!(close.origin.y, panel.origin.y + px(6.5));
        assert!(bounds(cx, "panel-maximize").origin.x < close.origin.x);
    }

    #[gpui::test]
    fn caption_buttons_sit_at_the_right_of_the_title_bar(cx: &mut TestAppContext) {
        let (_shell, cx) = cx.add_window_view(empty);
        cx.simulate_resize(size(px(1200.0), px(800.0)));
        cx.run_until_parked();

        // Three 46 px buttons, close at the right edge; the rest is the drag area.
        assert_eq!(bounds(cx, "caption-close").origin.x, px(1154.0));
        assert_eq!(bounds(cx, "caption-max").origin.x, px(1108.0));
        assert_eq!(bounds(cx, "caption-min").origin.x, px(1062.0));
        for name in ["caption-min", "caption-max", "caption-close"] {
            assert_eq!(bounds(cx, name).size.width, px(46.0), "{name}");
        }
        assert_eq!(bounds(cx, "title-drag").origin.x, px(0.0));
        // Less the two layout controls, 22 px each, 4 px apart and 4 px before the buttons.
        assert_eq!(bounds(cx, "title-drag").size.width, px(1010.0));
        assert_eq!(bounds(cx, "title-bar"), rect(0.0, 0.0, 1200.0, 35.0));
    }

    #[gpui::test]
    fn the_editor_fills_the_editor_area_below_its_tab(cx: &mut TestAppContext) {
        let (_shell, cx) = cx.add_window_view(|window, cx| {
            let mut shell = empty(window, cx);
            shell.show_text("hello", window, cx);
            shell
        });
        cx.simulate_resize(size(px(1200.0), px(800.0)));
        cx.run_until_parked();

        let area = bounds(cx, "editor-area");
        assert_eq!(bounds(cx, "tab-bar"), rect(348.0, 35.0, 852.0, 35.0));
        assert_eq!(bounds(cx, "tab-Untitled-1").origin, area.origin);
        assert_eq!(bounds(cx, "tab-Untitled-1").size.height, px(35.0));
        assert_eq!(bounds(cx, "editor"), rect(348.0, 70.0, 852.0, 708.0));
    }

    #[gpui::test]
    fn the_tab_shows_the_icon_of_the_file_and_whether_it_is_saved(cx: &mut TestAppContext) {
        let (shell, cx) = cx.add_window_view(|window, cx| {
            let mut shell = empty(window, cx);
            shell.show_text("", window, cx);
            shell
        });
        cx.simulate_resize(size(px(1200.0), px(800.0)));
        cx.run_until_parked();
        // Untitled text is plain text, which has an icon of its own.
        let icon = bounds(cx, "tab-icon-Untitled-1");
        assert_eq!(
            icon.origin.x - bounds(cx, "tab-Untitled-1").origin.x,
            px(10.0)
        );
        assert_eq!(icon.size, size(px(16.0), px(16.0)));
        assert!(cx.debug_bounds("tab-dirty-Untitled-1").is_none());

        cx.simulate_input("x");
        cx.run_until_parked();
        assert!(cx.debug_bounds("tab-dirty-x").is_some());

        // Without file icons, the name starts where the icon was.
        cx.update(|_, cx| crate::file_icons::use_icon_theme(None, None, cx).unwrap());
        cx.run_until_parked();
        assert!(cx.debug_bounds("tab-icon-x").is_none());
        drop(shell);
    }

    #[gpui::test]
    fn no_file_no_tab(cx: &mut TestAppContext) {
        let (_shell, cx) = cx.add_window_view(empty);
        cx.run_until_parked();
        assert!(cx.debug_bounds("tab-bar").is_none());
    }

    #[gpui::test]
    fn ctrl_f_finds_in_the_open_editor_from_anywhere(cx: &mut TestAppContext) {
        cx.update(keymap::install);
        let (shell, cx) = cx.add_window_view(|window, cx| {
            let mut shell = empty(window, cx);
            shell.show_text("hello", window, cx);
            // The keyboard is somewhere else in the window.
            window.focus(&shell.focus, cx);
            shell
        });
        cx.simulate_keystrokes("ctrl-f");
        let revealed = cx.update(|_, cx| {
            let view = &shell.read(cx).active_doc().unwrap().view;
            view.read(cx).editor.find_state().is_revealed
        });
        assert!(revealed);
    }

    #[gpui::test]
    fn edit_keys_elsewhere_do_not_change_the_open_editor(cx: &mut TestAppContext) {
        cx.update(keymap::install);
        let (shell, cx) = cx.add_window_view(|window, cx| {
            let mut shell = empty(window, cx);
            shell.show_text("hello", window, cx);
            window.focus(&shell.focus, cx);
            shell
        });
        cx.write_to_clipboard(gpui::ClipboardItem::new_string("pasted".into()));
        cx.simulate_keystrokes("ctrl-a ctrl-v ctrl-x");
        let text = cx.update(|_, cx| {
            let view = &shell.read(cx).active_doc().unwrap().view;
            view.read(cx).editor.buffer().text()
        });
        assert_eq!(text, "hello");
    }
}
