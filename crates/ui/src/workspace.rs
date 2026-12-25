//! The folder opened as the workspace: File > Open Folder, Close Folder, the folder from the command
//! line or the one that was open last, and what is kept for it. Follows VS Code 1.150.0's
//! `workbench.action.files.openFolder` and `workbench.action.closeFolder`; a folder opens in this
//! window, as a window load (`ShutdownReason.LOAD`) does: unsaved text is backed up with
//! `files.hotExit` `onExitAndWindowClose` and a folder open, and asked about otherwise
//! (`workingCopyBackupTracker.ts`).

#[cfg(all(test, windows))]
mod distro_tests;

use std::path::{Path, PathBuf};

use backend::{FileChange, FileError, relative};
use gpui::{
    AppContext, AsyncWindowContext, ClipboardItem, Context, Focusable, PathPromptOptions, Pixels,
    Point, WeakEntity, Window,
};
use search::FileSearchOptions;
use settings::HotExit;
use state::{Backups, EditorHistory, EditorsState, FindState, WorkspaceId, WorkspaceState};

use crate::context_menu::{ContextMenu, MenuEntry, MenuEvent};
use crate::editor_view::EditorView;
use crate::editors::part::DocId;
use crate::explorer::path_label;
use crate::files::{auto_save, may_discard};
use crate::notifications::{
    self,
    model::{Action, Actions, Notification, Severity},
};
use crate::shell::Shell;

/// The folder open in the window.
pub struct Workspace {
    pub folder: PathBuf,
    pub id: WorkspaceId,
    /// Find's options, kept for the folder.
    pub find: FindState,
}

impl Workspace {
    /// Whether a file is in the folder.
    pub fn contains(&self, path: &Path) -> bool {
        relative(&self.folder, path).is_some()
    }

    /// The folder's name, as the explorer and the title show it.
    pub fn name(&self) -> String {
        self.folder.file_name().map_or_else(
            || self.folder.to_string_lossy().into_owned(),
            |name| name.to_string_lossy().into_owned(),
        )
    }
}

impl Shell {
    /// `workbench.action.files.openFolder`
    pub fn choose_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let chosen = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: None,
        });
        self.start(window, cx, async |shell, cx| {
            if let Ok(Ok(Some(paths))) = chosen.await
                && let Some(folder) = paths.into_iter().next()
            {
                open_folder(&shell, Some(folder), cx).await;
            }
        });
    }

    /// `workbench.action.closeFolder`
    pub fn close_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.workspace.is_some() {
            self.start(window, cx, async |shell, cx| {
                open_folder(&shell, None, cx).await;
            });
        }
    }

    /// At the start: the folder from the command line, or else, without a file either, the folder
    /// that was open last. Then the file, or the editors and backups of the folder, or of the
    /// window without a folder.
    pub fn start_up(
        &mut self,
        folder: Option<PathBuf>,
        file: Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let last = || {
            let store = self.store.as_ref()?;
            let folder = store.load_last_folder().ok().flatten()?;
            WorkspaceId::for_folder(&folder).map(|_| folder)
        };
        let folder = folder.or_else(|| if file.is_none() { last() } else { None });
        let kept = match folder {
            Some(folder) => self.use_folder(Some(folder), window, cx),
            None => self.empty_window_editors(),
        };
        if let Some(file) = &file {
            self.remember_recent_file(file);
        }
        self.open_or_restore(file, kept, window, cx);
        self.restore_zen_mode(window, cx);
    }

    /// Makes `folder` the workspace, or none, now: what was kept of the folder before is saved,
    /// the editor is closed, and the folder's settings, backups, explorer and find options take
    /// over. Returns the editors that were open in the new folder.
    pub fn use_folder(
        &mut self,
        folder: Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<EditorsState> {
        self.save_workspace_state(cx);
        self.forget_editors(cx);
        self.unrestored = None;
        self.workspace = folder.and_then(|folder| {
            let folder = backend::wsl::usual(&folder);
            let id = WorkspaceId::for_folder(&folder)?;
            Some(Workspace {
                folder,
                id,
                find: FindState::default(),
            })
        });
        let kept = match (&self.workspace, &self.store) {
            (Some(workspace), Some(store)) => {
                store.load_workspace(&workspace.id).unwrap_or_else(|err| {
                    eprintln!("could not read what was kept of the folder: {err}");
                    WorkspaceState::default()
                })
            }
            _ => WorkspaceState::default(),
        };
        if let Some(workspace) = &mut self.workspace {
            workspace.find = kept.find;
        }
        // The Search view of another folder searched elsewhere: it starts again.
        let search = kept.search.clone();
        self.search_view.update(cx, |view, cx| {
            view.clear_results(cx);
            view.restore(&search, cx);
        });
        if let Some(folder) = self.workspace.as_ref().map(|w| w.folder.clone()) {
            self.remember_recent_folder(&folder);
        }
        self.editor_history = match &self.store {
            Some(store) => store
                .load_editor_history(self.workspace.as_ref().map(|w| &w.id))
                .unwrap_or_else(|err| {
                    eprintln!("could not read the editor history: {err}");
                    EditorHistory::default()
                }),
            None => EditorHistory::default(),
        };
        if let Some(dir) = &self.user_data_dir
            && self.backups.is_some()
        {
            let id = self.workspace.as_ref().map(|workspace| &workspace.id);
            self.backups = Some(Backups::for_workspace(dir, id));
        }
        if let Some(store) = &self.store {
            let folder = self.workspace.as_ref().map(|w| w.folder.as_path());
            if let Err(err) = store.save_last_folder(folder) {
                eprintln!("could not keep the folder: {err}");
            }
        }
        let root = self.workspace.as_ref().map(|w| w.folder.clone());
        self.explorer.update(cx, |explorer, cx| {
            explorer.set_root(root, &kept.expanded, kept.scroll_top, cx)
        });
        self.read_folder_settings(window, cx);
        self.index_files(cx);
        self.update_title(window, cx);
        window.focus(&self.focus, cx);
        cx.notify();
        match &self.workspace {
            Some(_) => kept.editors_or_open_file(),
            None => self.empty_window_editors(),
        }
    }

    /// The editors kept of the window without a folder.
    fn empty_window_editors(&self) -> Option<EditorsState> {
        let store = self.store.as_ref()?;
        store.load_empty_window().unwrap_or_else(|err| {
            eprintln!("could not read the editors of the window: {err}");
            None
        })
    }

    /// Keeps what is kept of the workspace: the explorer's open folders, the editors and find's
    /// options. Done when the folder changes, the window closes and the app quits. Without a
    /// folder, the editors are kept for the window.
    pub fn save_workspace_state(&mut self, cx: &mut Context<Self>) {
        self.keep_find_options(cx);
        let editors = self.editors_to_keep(cx);
        let Some(store) = &self.store else {
            return;
        };
        let id = self.workspace.as_ref().map(|workspace| &workspace.id);
        if let Err(err) = store.save_editor_history(id, &self.editor_history) {
            eprintln!("could not keep the editor history: {err}");
        }
        let Some(workspace) = &self.workspace else {
            if let Err(err) = store.save_empty_window(editors.as_ref()) {
                eprintln!("could not keep the editors of the window: {err}");
            }
            return;
        };
        let state = WorkspaceState {
            expanded: self.explorer.read(cx).expanded_relative(),
            scroll_top: self.explorer.read(cx).scroll_top(),
            open_file: self.active_doc().and_then(|doc| doc.path.clone()),
            find: workspace.find,
            editors,
            search: self.search_view.read(cx).state(cx),
        };
        if let Err(err) = store.save_workspace(&workspace.id, &state) {
            eprintln!("could not keep what is open in the folder: {err}");
        }
    }

    /// Takes find's options from the editor, to keep them for the folder.
    pub fn keep_find_options(&mut self, cx: &Context<Self>) {
        let Some(view) = self.active_view() else {
            return;
        };
        let Some(workspace) = &mut self.workspace else {
            return;
        };
        let find = view.read(cx).editor.find_state();
        workspace.find = FindState {
            match_case: find.match_case,
            whole_word: find.whole_word,
            regex: find.is_regex,
            preserve_case: find.preserve_case,
        };
    }

    /// Gives a new editor the folder's find options.
    pub fn apply_find_options(&self, view: &gpui::Entity<EditorView>, cx: &mut Context<Self>) {
        let Some(workspace) = &self.workspace else {
            return;
        };
        let find = workspace.find;
        view.update(cx, |view, _| {
            let change = editor::FindChange {
                is_regex: Some(find.regex),
                whole_word: Some(find.whole_word),
                match_case: Some(find.match_case),
                preserve_case: Some(find.preserve_case),
                ..editor::FindChange::default()
            };
            view.editor.change_find(change, false);
        });
    }

    /// Other programs changed files in the folder: the open file is read again, and the
    /// folder's settings when they changed.
    pub fn files_changed(
        &mut self,
        changes: &[FileChange],
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        self.open_file_changed(changes, window, cx);
        self.file_index_changed(changes, cx);
        self.preview_files_changed(changes, cx);
        self.images_changed(changes, cx);
        let Some(workspace) = &self.workspace else {
            return;
        };
        let settings = workspace.folder.join(".vscode").join("settings.json");
        let touched = changes
            .iter()
            .any(|change| relative(&change.path, &settings).is_some());
        if touched {
            self.reload_user_files(window, cx);
        }
    }

    /// How the files of the folder are searched: with its case.
    pub fn file_search_options(&self) -> FileSearchOptions {
        let mut options = FileSearchOptions::new(&self.settings);
        if let Some(workspace) = &self.workspace {
            options.ignore_case = backend::ignores_case(&workspace.folder);
        }
        options
    }

    /// The folder is open, and what is in it does not show.
    pub fn folder_not_read(&mut self, folder: &Path, error: &FileError, cx: &mut Context<Self>) {
        let message = match error {
            FileError::NotFound => format!("The folder '{}' does not exist.", folder.display()),
            error => format!("Could not read the folder '{}'. {error}", folder.display()),
        };
        let notification = notifications::error(message).with_id("folder-not-read");
        self.notify(notification, cx);
    }

    /// `WorkspaceWatcher.onDidWatchError` (`workspaceWatcher.ts`).
    pub fn folder_not_watched(&mut self, error: &FileError, cx: &mut Context<Self>) {
        let mut notification = if *error == FileError::WatchLimit {
            let message = "Unable to watch for file changes. Please follow the instructions link \
                           to resolve this issue.";
            let instructions = Action::new("instructions", "Instructions", |_, _, cx| {
                cx.open_url("https://go.microsoft.com/fwlink/?linkid=867693");
            });
            Notification::new(Severity::Warning, message)
                .with_actions(Actions::primary(vec![instructions]))
        } else {
            let message = format!(
                "File changes watcher stopped unexpectedly. Opening the folder again may enable \
                 it again. {error}"
            );
            Notification::new(Severity::Warning, message)
        };
        notification.sticky = true;
        self.notify(notification.with_id("folder-not-watched"), cx);
    }

    /// `files.autoSaveWorkspaceFilesOnly`: whether a file may save itself where it is.
    pub fn may_auto_save_at(&self, path: &Path) -> bool {
        !self.settings.files.auto_save_workspace_files_only
            || self.workspace.as_ref().is_some_and(|w| w.contains(path))
    }
}

/// Opens a folder in the window, or closes the one that is open, once the unsaved text is backed
/// up or asked about.
pub async fn open_folder(
    shell: &WeakEntity<Shell>,
    folder: Option<PathBuf>,
    cx: &mut AsyncWindowContext,
) {
    let back_up = shell.read_with(cx, |shell, _| {
        let back_up = shell.workspace.is_some()
            && shell.backups.is_some()
            && shell.settings.files.hot_exit == HotExit::OnExitAndWindowClose;
        let all: Vec<DocId> = shell.documents.iter().map(|doc| doc.id).collect();
        (back_up, all)
    });
    let Ok((back_up, all)) = back_up else { return };
    let go_on = if back_up {
        auto_save::back_up_for_exit(shell, cx).await
    } else {
        may_discard(shell, &all, cx).await
    };
    if !go_on {
        return;
    }
    let _ = shell.update_in(cx, |shell, window, cx| {
        let kept = shell.use_folder(folder, window, cx);
        shell.open_or_restore(None, kept, window, cx);
    });
}

/// What a context menu belongs to: where its items run, and what has the keyboard after it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuOwner {
    Explorer,
    /// A tab, or the actions beside the tabs: the items work on the editor or the group the
    /// menu was opened on (`editors.menu_editor`), and the editor has the keyboard after them.
    Editors,
    /// A dropdown of the notification center, which has the keyboard after it: its items run in
    /// the window.
    Notifications,
}

impl Shell {
    /// Opens a context menu; a picked item runs where the menu belongs, which has the keyboard
    /// again.
    pub fn show_context_menu(
        &mut self,
        entries: Vec<MenuEntry>,
        position: Point<Pixels>,
        owner: MenuOwner,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let menu = cx.new(|cx| ContextMenu::new(entries, position, window, cx));
        let subscription = cx.subscribe_in(&menu, window, move |shell, _, event, window, cx| {
            shell.context_menu = None;
            let explorer = shell.explorer.clone();
            match (owner, event) {
                (MenuOwner::Explorer, MenuEvent::Picked(command)) => {
                    window.focus(&explorer.focus_handle(cx), cx);
                    let ran = explorer.update(cx, |explorer, cx| explorer.run(command, window, cx));
                    if *command == "markdown.showPreview" {
                        let paths = explorer.read(cx).target_paths();
                        shell.preview_files(paths, window, cx);
                    } else if !ran {
                        shell.run(command, window, cx);
                    }
                }
                (MenuOwner::Explorer, MenuEvent::Dismissed { refocus }) => {
                    if *refocus {
                        window.focus(&explorer.focus_handle(cx), cx);
                    }
                }
                (MenuOwner::Editors, MenuEvent::Picked(command)) => {
                    shell.focus_active_editor(window, cx);
                    shell.run(command, window, cx);
                }
                (MenuOwner::Editors, MenuEvent::Dismissed { refocus }) => {
                    if *refocus {
                        shell.focus_active_editor(window, cx);
                    }
                }
                (MenuOwner::Notifications, MenuEvent::Picked(command)) => {
                    shell.focus_notification_center(window, cx);
                    shell.run(command, window, cx);
                }
                (MenuOwner::Notifications, MenuEvent::Dismissed { refocus }) => {
                    if *refocus {
                        shell.focus_notification_center(window, cx);
                    }
                }
            }
            shell.editors.menu_editor = None;
            shell.menu_image = None;
            explorer.update(cx, |explorer, _| explorer.menu_closed());
            cx.notify();
        });
        self.context_menu = Some((menu, subscription));
        cx.notify();
    }

    /// `revealFileInOS` away from the explorer, and `revealActiveFileInWindows`: the open file.
    pub fn reveal_open_file(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(path) = self.command_doc().and_then(|doc| doc.path.clone()) {
            cx.reveal_path(&path);
        }
    }

    /// `copyFilePath` away from the explorer, and `copyPathOfActiveFile`.
    pub fn copy_open_file_path(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.copy_open_path(false, cx);
    }

    /// `copyRelativeFilePath` away from the explorer.
    pub fn copy_open_file_relative_path(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.copy_open_path(true, cx);
    }

    fn copy_open_path(&self, relative: bool, cx: &mut Context<Self>) {
        let Some(path) = self.command_doc().and_then(|doc| doc.path.clone()) else {
            return;
        };
        let explorer = &self.settings.explorer;
        let separator = if relative {
            explorer.copy_relative_path_separator
        } else {
            explorer.copy_path_separator
        };
        let root = self
            .workspace
            .as_ref()
            .map(|workspace| workspace.folder.as_path());
        let label = path_label(&path, root, relative, separator);
        cx.write_to_clipboard(ClipboardItem::new_string(label));
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::rc::Rc;
    use std::sync::Arc;

    use gpui::{Entity, Focusable, TestAppContext, VisualTestContext};
    use state::StateStore;
    use tempfile::{TempDir, tempdir};

    use super::*;

    struct Setup {
        user: TempDir,
        project: TempDir,
    }

    /// A user data folder and a project with a file in it.
    fn setup() -> Setup {
        let project = tempdir().unwrap();
        fs::create_dir(project.path().join("src")).unwrap();
        fs::write(project.path().join("src/lib.rs"), "fn main() {}").unwrap();
        fs::write(project.path().join("README.md"), "readme").unwrap();
        Setup {
            user: tempdir().unwrap(),
            project,
        }
    }

    fn start<'a>(
        cx: &'a mut TestAppContext,
        setup: &Setup,
        folder: Option<PathBuf>,
        file: Option<PathBuf>,
    ) -> (Entity<Shell>, &'a mut VisualTestContext) {
        cx.update(crate::keymap::install);
        let user = setup.user.path().to_owned();
        let (shell, cx) = cx.add_window_view(|window, cx| {
            let store = Rc::new(StateStore::open(&user).unwrap());
            let mut shell = Shell::new(Arc::new(backend::LocalBackend), Some(store), window, cx);
            shell.use_files_in(&user, window, cx);
            shell.keep_backups_in(&user);
            shell.start_up(folder, file, window, cx);
            shell
        });
        cx.run_until_parked();
        (shell, cx)
    }

    fn title(shell: &Entity<Shell>, cx: &VisualTestContext) -> String {
        shell.read_with(cx, |shell, _| shell.title.to_string())
    }

    #[gpui::test]
    fn a_folder_from_the_command_line_is_the_workspace(cx: &mut TestAppContext) {
        let setup = setup();
        let folder = setup.project.path().to_owned();
        let (shell, cx) = start(cx, &setup, Some(folder.clone()), None);
        let name = folder.file_name().unwrap().to_string_lossy().into_owned();
        assert_eq!(title(&shell, cx), format!("{name} - xscode"));
        assert!(cx.debug_bounds("explorer-row-src").is_some());
        assert!(cx.debug_bounds("explorer-row-README.md").is_some());
        shell.read_with(cx, |shell, _| {
            assert_eq!(shell.workspace.as_ref().unwrap().folder, folder);
        });
    }

    #[gpui::test]
    fn without_a_folder_the_explorer_offers_to_open_one(cx: &mut TestAppContext) {
        let setup = setup();
        let (shell, cx) = start(cx, &setup, None, None);
        assert_eq!(title(&shell, cx), "xscode");
        assert!(cx.debug_bounds("explorer-open-folder").is_some());
    }

    #[gpui::test]
    fn the_last_folder_and_its_file_open_again(cx: &mut TestAppContext) {
        let setup = setup();
        let folder = setup.project.path().to_owned();
        let readme = folder.join("README.md");
        {
            let (shell, cx) = start(cx, &setup, Some(folder.clone()), Some(readme.clone()));
            cx.simulate_resize(gpui::size(gpui::px(1200.0), gpui::px(800.0)));
            cx.run_until_parked();
            let src = cx.debug_bounds("explorer-row-src").unwrap();
            cx.simulate_click(src.center(), gpui::Modifiers::none());
            cx.run_until_parked();
            shell.update(cx, |shell, cx| shell.save_workspace_state(cx));
            // The state file is open while the window is.
            cx.update(|window, _| window.remove_window());
            cx.run_until_parked();
            drop(shell);
        }
        cx.run_until_parked();
        let (shell, cx) = start(cx, &setup, None, None);
        shell.read_with(cx, |shell, _| {
            assert_eq!(shell.workspace.as_ref().unwrap().folder, folder);
            assert_eq!(shell.active_doc().unwrap().path, Some(readme.clone()));
        });
        // The folders that were open, open again.
        assert!(cx.debug_bounds("explorer-row-lib.rs").is_some());
    }

    #[gpui::test]
    fn close_folder_closes_the_editor_and_forgets_the_folder(cx: &mut TestAppContext) {
        let setup = setup();
        let folder = setup.project.path().to_owned();
        let readme = folder.join("README.md");
        let (shell, cx) = start(cx, &setup, Some(folder), Some(readme));
        cx.simulate_keystrokes("ctrl-k f");
        cx.run_until_parked();
        shell.read_with(cx, |shell, _| {
            assert!(shell.workspace.is_none());
            assert!(shell.active_doc().is_none());
            let store = shell.store.as_ref().unwrap();
            assert_eq!(store.load_last_folder().unwrap(), None);
        });
    }

    #[gpui::test]
    fn unsaved_text_is_asked_about_before_the_folder_changes(cx: &mut TestAppContext) {
        let setup = setup();
        let folder = setup.project.path().to_owned();
        let readme = folder.join("README.md");
        let (shell, cx) = start(cx, &setup, Some(folder), Some(readme.clone()));
        cx.simulate_input("x");
        cx.simulate_keystrokes("ctrl-k f");
        cx.run_until_parked();
        assert!(cx.has_pending_prompt());
        cx.simulate_prompt_answer("Cancel");
        cx.run_until_parked();
        shell.read_with(cx, |shell, _| assert!(shell.workspace.is_some()));
        cx.simulate_keystrokes("ctrl-k f");
        cx.run_until_parked();
        cx.simulate_prompt_answer("Save");
        cx.run_until_parked();
        assert_eq!(fs::read_to_string(&readme).unwrap(), "xreadme");
        shell.read_with(cx, |shell, _| assert!(shell.workspace.is_none()));
    }

    #[gpui::test]
    fn backups_are_kept_per_folder(cx: &mut TestAppContext) {
        let setup = setup();
        fs::create_dir_all(setup.user.path().join("User")).unwrap();
        fs::write(
            setup.user.path().join("User/settings.json"),
            r#"{ "files.hotExit": "onExitAndWindowClose" }"#,
        )
        .unwrap();
        let folder = setup.project.path().to_owned();
        let readme = folder.join("README.md");
        let (shell, cx) = start(cx, &setup, Some(folder.clone()), Some(readme.clone()));
        cx.simulate_input("x");
        // With a folder open and `onExitAndWindowClose`, the text is backed up, not asked about.
        cx.simulate_keystrokes("ctrl-k f");
        cx.run_until_parked();
        assert!(!cx.has_pending_prompt());
        let id = WorkspaceId::for_folder(&folder).unwrap();
        let backups = Backups::for_workspace(setup.user.path(), Some(&id));
        assert_eq!(backups.list().len(), 1);
        assert!(Backups::new(setup.user.path()).list().is_empty());
        // Back in the folder, the unsaved text is there again.
        cx.update(|window, cx| {
            shell.update(cx, |shell, cx| {
                let reopen = shell.use_folder(Some(folder.clone()), window, cx);
                shell.open_or_restore(None, reopen, window, cx);
            });
        });
        cx.run_until_parked();
        shell.read_with(cx, |shell, cx| {
            let doc = shell.active_doc().unwrap();
            assert_eq!(doc.view.read(cx).editor.buffer().text(), "xreadme");
        });
    }

    #[gpui::test]
    fn folder_settings_go_over_the_users(cx: &mut TestAppContext) {
        let setup = setup();
        let folder = setup.project.path().to_owned();
        fs::create_dir(folder.join(".vscode")).unwrap();
        fs::write(
            folder.join(".vscode/settings.json"),
            r#"{ "editor.tabSize": 7, "files.exclude": { "README.md": true } }"#,
        )
        .unwrap();
        let (shell, cx) = start(cx, &setup, Some(folder), None);
        shell.read_with(cx, |shell, _| assert_eq!(shell.settings.editor.tab_size, 7));
        assert!(cx.debug_bounds("explorer-row-README.md").is_none());
        cx.simulate_keystrokes("ctrl-k f");
        cx.run_until_parked();
        shell.read_with(cx, |shell, _| assert_eq!(shell.settings.editor.tab_size, 4));
    }

    #[gpui::test]
    fn folder_settings_changed_by_another_program_apply(cx: &mut TestAppContext) {
        let setup = setup();
        let folder = setup.project.path().to_owned();
        let (shell, cx) = start(cx, &setup, Some(folder.clone()), None);
        let explorer = shell.read_with(cx, |shell, _| shell.explorer.clone());
        crate::explorer::tests::watch(&explorer, cx);
        fs::create_dir(folder.join(".vscode")).unwrap();
        fs::write(
            folder.join(".vscode/settings.json"),
            r#"{ "editor.tabSize": 3 }"#,
        )
        .unwrap();
        crate::explorer::tests::until(cx, |cx| {
            shell.read_with(cx, |shell, _| shell.settings.editor.tab_size == 3)
        });
    }

    #[gpui::test]
    fn renaming_the_open_file_in_the_explorer_renames_the_editor(cx: &mut TestAppContext) {
        let setup = setup();
        let folder = setup.project.path().to_owned();
        let readme = folder.join("README.md");
        let (shell, cx) = start(cx, &setup, Some(folder.clone()), Some(readme));
        cx.simulate_input("x");
        let explorer = shell.read_with(cx, |shell, _| shell.explorer.clone());
        cx.update(|window, cx| {
            let focus = explorer.read(cx).focus_handle(cx);
            window.focus(&focus, cx);
        });
        cx.simulate_keystrokes("f2");
        // The whole name, to change the language too.
        cx.simulate_keystrokes("ctrl-a");
        cx.simulate_input("notes.txt");
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        let name = folder.file_name().unwrap().to_string_lossy().into_owned();
        assert_eq!(
            title(&shell, cx),
            format!("\u{25cf} notes.txt - {name} - xscode")
        );
        shell.read_with(cx, |shell, _| {
            let doc = shell.active_doc().unwrap();
            assert_eq!(doc.path, Some(folder.join("notes.txt")));
            assert_eq!(doc.language_id, "plaintext");
        });
        // Saving writes the new file.
        cx.update(|window, cx| shell.update(cx, |shell, cx| shell.save_file(window, cx)));
        cx.run_until_parked();
        assert_eq!(
            fs::read_to_string(folder.join("notes.txt")).unwrap(),
            "xreadme"
        );
    }

    /// The folder open, README.md in the editor, and the folder watched.
    fn watching<'a>(
        cx: &'a mut TestAppContext,
        setup: &Setup,
    ) -> (Entity<Shell>, PathBuf, &'a mut VisualTestContext) {
        let folder = setup.project.path().to_owned();
        let readme = folder.join("README.md");
        let (shell, cx) = start(cx, setup, Some(folder), Some(readme.clone()));
        let explorer = shell.read_with(cx, |shell, _| shell.explorer.clone());
        crate::explorer::tests::watch(&explorer, cx);
        (shell, readme, cx)
    }

    fn text(shell: &Entity<Shell>, cx: &VisualTestContext) -> String {
        shell.read_with(cx, |shell, cx| {
            let doc = shell.active_doc().unwrap();
            doc.view.read(cx).editor.buffer().text()
        })
    }

    #[gpui::test]
    fn an_open_file_changed_by_another_program_is_read_again(cx: &mut TestAppContext) {
        let setup = setup();
        let (shell, readme, cx) = watching(cx, &setup);
        fs::write(&readme, "theirs").unwrap();
        let took = crate::explorer::tests::until(cx, |cx| text(&shell, cx) == "theirs");
        assert!(took < std::time::Duration::from_secs(1), "took {took:?}");
        assert!(!title(&shell, cx).starts_with('\u{25cf}'));
        // As an edit: undo goes back to what was read before, unsaved.
        cx.simulate_keystrokes("ctrl-z");
        cx.run_until_parked();
        assert_eq!(text(&shell, cx), "readme");
        assert!(title(&shell, cx).starts_with('\u{25cf}'));
    }

    #[gpui::test]
    fn unsaved_changes_stay_when_another_program_changes_the_file(cx: &mut TestAppContext) {
        let setup = setup();
        let (shell, readme, cx) = watching(cx, &setup);
        cx.simulate_input("x");
        fs::write(&readme, "theirs").unwrap();
        // The explorer sees the change; the editor keeps its text.
        fs::write(setup.project.path().join("probe.txt"), "").unwrap();
        crate::explorer::tests::until(cx, |cx| cx.debug_bounds("explorer-row-probe.txt").is_some());
        assert_eq!(text(&shell, cx), "xreadme");
    }

    #[gpui::test]
    fn a_deleted_open_file_is_struck_through_and_saving_makes_it_again(cx: &mut TestAppContext) {
        let setup = setup();
        let (shell, readme, cx) = watching(cx, &setup);
        fs::remove_file(&readme).unwrap();
        crate::explorer::tests::until(cx, |cx| {
            shell.read_with(cx, |shell, _| shell.active_doc().unwrap().deleted)
        });
        assert_eq!(text(&shell, cx), "readme");
        assert!(cx.debug_bounds("tab-name-README.md").is_some());
        cx.update(|window, cx| shell.update(cx, |shell, cx| shell.save_file(window, cx)));
        cx.run_until_parked();
        assert_eq!(fs::read_to_string(&readme).unwrap(), "readme");
        shell.read_with(cx, |shell, _| assert!(!shell.active_doc().unwrap().deleted));
    }

    #[gpui::test]
    fn a_file_deleted_and_made_again_at_once_is_not_taken_for_deleted(cx: &mut TestAppContext) {
        let setup = setup();
        let (shell, readme, cx) = watching(cx, &setup);
        // As editors save: delete, then write.
        fs::remove_file(&readme).unwrap();
        fs::write(&readme, "saved").unwrap();
        crate::explorer::tests::until(cx, |cx| text(&shell, cx) == "saved");
        shell.read_with(cx, |shell, _| assert!(!shell.active_doc().unwrap().deleted));
    }

    #[gpui::test]
    fn deleting_the_open_file_in_the_explorer_closes_it(cx: &mut TestAppContext) {
        let setup = setup();
        let folder = setup.project.path().to_owned();
        let readme = folder.join("README.md");
        let (shell, cx) = start(cx, &setup, Some(folder), Some(readme.clone()));
        cx.simulate_input("x");
        let explorer = shell.read_with(cx, |shell, _| shell.explorer.clone());
        cx.update(|window, cx| {
            let handle = explorer.read(cx).focus_handle(cx);
            window.focus(&handle, cx);
        });
        cx.run_until_parked();
        cx.simulate_keystrokes("shift-delete");
        cx.run_until_parked();
        // Asked once, about the unsaved change.
        cx.simulate_prompt_answer("Delete");
        cx.run_until_parked();
        assert!(!cx.has_pending_prompt());
        assert!(!readme.exists());
        shell.read_with(cx, |shell, _| assert!(shell.active_doc().is_none()));
        assert!(!title(&shell, cx).contains("README"));
    }

    /// The folder open in a window large enough for the explorer, with nothing in the editor.
    fn with_menu<'a>(
        cx: &'a mut TestAppContext,
        setup: &Setup,
    ) -> (Entity<Shell>, &'a mut VisualTestContext) {
        let folder = setup.project.path().to_owned();
        let (shell, cx) = start(cx, setup, Some(folder), None);
        cx.simulate_resize(gpui::size(gpui::px(1200.0), gpui::px(800.0)));
        cx.run_until_parked();
        (shell, cx)
    }

    fn right_click(cx: &mut VisualTestContext, at: gpui::Point<gpui::Pixels>) {
        let none = gpui::Modifiers::none();
        cx.simulate_mouse_down(at, gpui::MouseButton::Right, none);
        cx.simulate_mouse_up(at, gpui::MouseButton::Right, none);
        cx.run_until_parked();
    }

    fn menu(shell: &Entity<Shell>, cx: &VisualTestContext) -> Option<Vec<String>> {
        shell.read_with(cx, |shell, cx| {
            let (menu, _) = shell.context_menu.as_ref()?;
            Some(menu.read(cx).labels())
        })
    }

    fn pick(cx: &mut VisualTestContext, command: &str) {
        let name = format!("menu-item-{command}");
        let at = cx.debug_bounds(Box::leak(name.into_boxed_str())).unwrap();
        cx.simulate_click(at.center(), gpui::Modifiers::none());
        cx.run_until_parked();
    }

    fn clipboard(cx: &VisualTestContext) -> String {
        let item = cx.read_from_clipboard().unwrap();
        item.text().unwrap()
    }

    #[gpui::test]
    fn right_click_on_a_file_shows_vscodes_items_with_their_keys(cx: &mut TestAppContext) {
        let setup = setup();
        let (shell, cx) = with_menu(cx, &setup);
        let row = cx.debug_bounds("explorer-row-README.md").unwrap();
        right_click(cx, row.center());
        let reveal = if cfg!(windows) {
            "Reveal in File Explorer"
        } else {
            "Reveal in Finder"
        };
        assert_eq!(
            menu(&shell, cx).unwrap(),
            [
                format!("{reveal} (Shift+Alt+R)"),
                "Open Preview".into(),
                "-".into(),
                "Cut (Ctrl+X)".into(),
                "Copy (Ctrl+C)".into(),
                "-".into(),
                "Copy Path (Shift+Alt+C)".into(),
                "Copy Relative Path (Ctrl+K Ctrl+Shift+C)".into(),
                "-".into(),
                "Rename... (F2)".into(),
                "Delete (Delete)".into(),
            ]
        );
        // The row is selected, and the item runs on it.
        pick(cx, "copyRelativeFilePath");
        assert_eq!(clipboard(cx), "README.md");
        assert!(menu(&shell, cx).is_none());
        let explorer = shell.read_with(cx, |shell, _| shell.explorer.clone());
        cx.update(|window, cx| {
            assert!(explorer.read(cx).focus_handle(cx).is_focused(window));
        });
        // Delete, picked, asks as the key does.
        right_click(cx, row.center());
        pick(cx, "moveFileToTrash");
        assert!(cx.has_pending_prompt());
        cx.simulate_prompt_answer("Cancel");
    }

    #[gpui::test]
    fn right_click_below_the_rows_works_on_the_folder(cx: &mut TestAppContext) {
        let setup = setup();
        let (shell, cx) = with_menu(cx, &setup);
        let list = cx.debug_bounds("explorer-list").unwrap();
        let below = gpui::point(list.center().x, list.bottom() - gpui::px(10.0));
        right_click(cx, below);
        let labels = menu(&shell, cx).unwrap();
        assert_eq!(labels[..2], ["New File...", "New Folder..."]);
        assert!(labels.contains(&"Paste (Ctrl+V) (disabled)".to_owned()));
        assert!(!labels.iter().any(|label| label.starts_with("Rename")));
        pick(cx, "copyFilePath");
        let folder = setup.project.path().to_string_lossy().into_owned();
        let copied = clipboard(cx);
        assert!(copied.eq_ignore_ascii_case(&folder), "{copied} {folder}");
        // New File names a file in the folder.
        right_click(cx, below);
        pick(cx, "explorer.newFile");
        assert!(cx.debug_bounds("explorer-name-box").is_some());
        cx.simulate_input("new.txt");
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert!(setup.project.path().join("new.txt").is_file());
    }

    #[gpui::test]
    fn escape_or_a_click_elsewhere_closes_the_menu(cx: &mut TestAppContext) {
        let setup = setup();
        let (shell, cx) = with_menu(cx, &setup);
        let row = cx.debug_bounds("explorer-row-src").unwrap();
        right_click(cx, row.center());
        assert!(menu(&shell, cx).is_some());
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        assert!(menu(&shell, cx).is_none());
        right_click(cx, row.center());
        let editor = cx.debug_bounds("editor-area").unwrap();
        cx.simulate_click(editor.center(), gpui::Modifiers::none());
        assert!(menu(&shell, cx).is_none());
        // The folder was not opened or closed by the right-clicks.
        let lib = cx.debug_bounds("explorer-row-lib.rs");
        assert!(lib.is_none());
    }

    #[gpui::test]
    fn copy_path_away_from_the_explorer_copies_the_open_files(cx: &mut TestAppContext) {
        let setup = setup();
        let folder = setup.project.path().to_owned();
        let readme = folder.join("src").join("lib.rs");
        let (_shell, cx) = start(cx, &setup, Some(folder), Some(readme));
        cx.simulate_keystrokes("ctrl-k ctrl-shift-c");
        cx.run_until_parked();
        let expected = if cfg!(windows) {
            r"src\lib.rs"
        } else {
            "src/lib.rs"
        };
        assert_eq!(clipboard(cx), expected);
    }

    #[gpui::test]
    fn find_options_are_kept_per_folder(cx: &mut TestAppContext) {
        let setup = setup();
        let folder = setup.project.path().to_owned();
        let readme = folder.join("README.md");
        let (shell, cx) = start(cx, &setup, Some(folder.clone()), Some(readme.clone()));
        cx.simulate_keystrokes("alt-c");
        cx.run_until_parked();
        shell.update(cx, |shell, cx| shell.save_workspace_state(cx));
        let id = WorkspaceId::for_folder(&folder).unwrap();
        let kept = shell.read_with(cx, |shell, _| {
            shell.store.as_ref().unwrap().load_workspace(&id).unwrap()
        });
        assert!(kept.find.match_case);
        // Back in the folder, a file opened has them too.
        cx.simulate_keystrokes("ctrl-k f");
        cx.run_until_parked();
        cx.update(|window, cx| {
            shell.update(cx, |shell, cx| {
                shell.use_folder(Some(folder.clone()), window, cx);
                shell.open_from_explorer(folder.join("src").join("lib.rs"), true, window, cx);
            });
        });
        cx.run_until_parked();
        shell.read_with(cx, |shell, cx| {
            let doc = shell.active_doc().unwrap();
            assert!(doc.view.read(cx).editor.find_state().match_case);
        });
    }

    #[gpui::test]
    fn files_outside_the_folder_do_not_save_themselves_with_workspace_files_only(
        cx: &mut TestAppContext,
    ) {
        let setup = setup();
        fs::create_dir_all(setup.user.path().join("User")).unwrap();
        fs::write(
            setup.user.path().join("User/settings.json"),
            r#"{ "files.autoSave": "afterDelay", "files.autoSaveWorkspaceFilesOnly": true }"#,
        )
        .unwrap();
        let outside = tempdir().unwrap();
        let file = outside.path().join("notes.txt");
        fs::write(&file, "notes").unwrap();
        let folder = setup.project.path().to_owned();
        let (shell, cx) = start(cx, &setup, Some(folder.clone()), Some(file.clone()));
        cx.simulate_input("x");
        cx.executor()
            .advance_clock(std::time::Duration::from_secs(2));
        cx.run_until_parked();
        assert_eq!(fs::read_to_string(&file).unwrap(), "notes");
        cx.update(|window, cx| {
            shell.update(cx, |shell, cx| {
                shell.open_from_explorer(folder.join("README.md"), true, window, cx);
            });
        });
        cx.run_until_parked();
        // The file outside keeps its changes in its tab.
        assert!(!cx.has_pending_prompt());
        cx.simulate_input("y");
        cx.executor()
            .advance_clock(std::time::Duration::from_secs(2));
        cx.run_until_parked();
        assert_eq!(
            fs::read_to_string(folder.join("README.md")).unwrap(),
            "yreadme"
        );
        assert_eq!(fs::read_to_string(&file).unwrap(), "notes");
    }
}
