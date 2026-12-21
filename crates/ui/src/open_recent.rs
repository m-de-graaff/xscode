//! File > Open Recent (Ctrl+R): the folders and files opened before. Follows VS Code 1.150.0's
//! `BaseOpenRecentAction` of `src/vs/workbench/browser/actions/windowActions.ts` (MIT, Copyright
//! (c) Microsoft Corporation): the folders under "folders", the files under "files", each with
//! its name and the folder it is in; the keyboard on the second row when the first is the folder
//! of this window. A folder opens in this window, a file in an editor.

use std::path::{Path, PathBuf};

use gpui::{Context, Window};
use state::RecentlyOpened;
use state::recent::same_path;

use crate::icons;
use crate::quick_access::Purpose;
use crate::quick_pick::{QuickButton, QuickItem, RowIcon};
use crate::shell::Shell;
use crate::workspace::open_folder;

/// A row of Open Recent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Recent {
    Folder(PathBuf),
    File(PathBuf),
}

impl Recent {
    fn path(&self) -> &Path {
        match self {
            Recent::Folder(path) | Recent::File(path) => path,
        }
    }
}

/// `splitRecentLabel`: the name, and the folder it is in.
fn split_label(path: &Path) -> (String, Option<String>) {
    let name = path
        .file_name()
        .map_or_else(|| path.to_string_lossy(), |name| name.to_string_lossy())
        .into_owned();
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .map(|parent| parent.to_string_lossy().into_owned());
    (name, parent)
}

/// The rows: the folders, then the files. `current`: the folder of this window, whose row has
/// "Folder Opened in Active Window" in place of the remove button.
pub fn recent_rows(
    recent: &RecentlyOpened,
    current: Option<&Path>,
) -> (Vec<Recent>, Vec<QuickItem>) {
    let entries: Vec<Recent> = recent
        .folders
        .iter()
        .cloned()
        .map(Recent::Folder)
        .chain(recent.files.iter().cloned().map(Recent::File))
        .collect();
    let mut items = Vec::new();
    for (index, entry) in entries.iter().enumerate() {
        let (name, parent) = split_label(entry.path());
        let mut item = QuickItem::new(name);
        if let Some(parent) = parent {
            item = item.with_description(parent);
        }
        let is_current = matches!(entry, Recent::Folder(path)
            if current.is_some_and(|current| same_path(path, current)));
        item = match entry {
            Recent::Folder(path) => item.with_icon(RowIcon::Folder(path.clone())),
            Recent::File(path) => item.with_icon(RowIcon::File(path.clone())),
        };
        item = item.with_button(if is_current {
            QuickButton {
                icon: icons::APP_WINDOW,
                tooltip: "Folder Opened in Active Window",
                always_visible: true,
            }
        } else {
            QuickButton {
                icon: icons::CLOSE,
                tooltip: "Remove from Recently Opened",
                always_visible: false,
            }
        });
        let first_of_kind = match entry {
            Recent::Folder(_) => index == 0,
            Recent::File(_) => !matches!(entries.get(index.wrapping_sub(1)), Some(Recent::File(_))),
        };
        if first_of_kind {
            item.separator = Some(match entry {
                Recent::Folder(_) => "folders".to_owned(),
                Recent::File(_) => "files".to_owned(),
            });
        }
        items.push(item);
    }
    (entries, items)
}

impl Shell {
    /// `workbench.action.openRecent`: Ctrl+R.
    pub fn open_recent(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let current = self
            .workspace
            .as_ref()
            .map(|workspace| workspace.folder.clone());
        let (entries, items) = recent_rows(&self.recently_opened, current.as_deref());
        let first_is_current = matches!(entries.first(), Some(Recent::Folder(path))
            if current.as_deref().is_some_and(|current| same_path(path, current)));
        let active = usize::from(first_is_current && entries.len() > 1);
        let pick = self.open_quick_pick(
            "Select to open (hold Ctrl-key to force new window or Alt-key for same window)",
            items,
            Purpose::Recent(entries),
            window,
            cx,
        );
        pick.update(cx, |pick, cx| {
            pick.set_match_description(true, cx);
            pick.set_active_item(active);
            pick.set_context_keys(&["inQuickOpen", "inRecentFilesPicker"], cx);
        });
    }

    /// A row was chosen: its folder opens in this window, or its file in an editor.
    pub(crate) fn recent_picked(
        &mut self,
        entry: Recent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.close_quick_pick(false, window, cx);
        match entry {
            Recent::Folder(folder) => {
                self.start(window, cx, async move |shell, cx| {
                    open_folder(&shell, Some(folder), cx).await;
                });
            }
            Recent::File(file) => {
                self.remember_recent_file(&file);
                self.open(file, window, cx);
            }
        }
    }

    /// A row's button: the remove button takes it out of the list; the current folder's does
    /// nothing.
    pub(crate) fn recent_button(&mut self, row: usize, cx: &mut Context<Self>) {
        let current = self
            .workspace
            .as_ref()
            .map(|workspace| workspace.folder.clone());
        let Some(input) = &mut self.quick_input else {
            return;
        };
        let Purpose::Recent(entries) = &mut input.purpose else {
            return;
        };
        let Some(entry) = entries.get(row).cloned() else {
            return;
        };
        if matches!(&entry, Recent::Folder(path)
            if current.as_deref().is_some_and(|current| same_path(path, current)))
        {
            return;
        }
        let keep: Vec<bool> = (0..entries.len()).map(|index| index != row).collect();
        entries.remove(row);
        let pick = input.pick.clone();
        pick.update(cx, |pick, cx| pick.keep_items(&keep, cx));
        self.recently_opened.remove(entry.path());
        self.save_recently_opened();
    }

    /// A folder opened in this window goes first in Open Recent.
    pub(crate) fn remember_recent_folder(&mut self, folder: &Path) {
        self.recently_opened.add_folder(folder);
        self.save_recently_opened();
    }

    /// A file opened from outside the folder's tree, as File > Open File does, goes first in
    /// Open Recent.
    pub(crate) fn remember_recent_file(&mut self, file: &Path) {
        self.recently_opened.add_file(file);
        self.save_recently_opened();
    }

    fn save_recently_opened(&self) {
        if let Some(store) = &self.store
            && let Err(err) = store.save_recently_opened(&self.recently_opened)
        {
            eprintln!("could not save the recently opened: {err}");
        }
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;
    use std::sync::Arc;

    use gpui::{Entity, TestAppContext, VisualTestContext};
    use state::StateStore;
    use tempfile::{TempDir, tempdir};

    use super::*;

    fn recent(folders: &[&str], files: &[&str]) -> RecentlyOpened {
        RecentlyOpened {
            folders: folders.iter().map(PathBuf::from).collect(),
            files: files.iter().map(PathBuf::from).collect(),
        }
    }

    #[test]
    fn folders_then_files_each_with_the_folder_it_is_in() {
        let (_, items) = recent_rows(
            &recent(&["C:/dev/a", "C:/dev/b"], &["C:/notes/todo.md"]),
            Some(Path::new("C:/dev/a")),
        );
        let rows: Vec<(&str, Option<&str>, Option<&str>, &str)> = items
            .iter()
            .map(|item| {
                (
                    item.label.as_str(),
                    item.description.as_deref(),
                    item.separator.as_deref(),
                    item.buttons[0].tooltip,
                )
            })
            .collect();
        assert_eq!(
            rows,
            [
                (
                    "a",
                    Some("C:/dev"),
                    Some("folders"),
                    "Folder Opened in Active Window"
                ),
                ("b", Some("C:/dev"), None, "Remove from Recently Opened"),
                (
                    "todo.md",
                    Some("C:/notes"),
                    Some("files"),
                    "Remove from Recently Opened"
                ),
            ]
        );
    }

    struct Setup {
        user: TempDir,
        folders: [TempDir; 2],
    }

    fn start<'a>(
        cx: &'a mut TestAppContext,
        setup: &Setup,
    ) -> (Entity<Shell>, &'a mut VisualTestContext) {
        cx.update(crate::keymap::install);
        let user = setup.user.path().to_owned();
        let first = setup.folders[0].path().to_owned();
        let second = setup.folders[1].path().to_owned();
        let (shell, cx) = cx.add_window_view(move |window, cx| {
            let store = Rc::new(StateStore::open(&user).unwrap());
            let mut shell = Shell::new(Arc::new(backend::LocalBackend), Some(store), window, cx);
            shell.use_files_in(&user, window, cx);
            // The second was open before the first.
            shell.remember_recent_folder(&second);
            shell.start_up(Some(first), None, window, cx);
            shell
        });
        cx.run_until_parked();
        (shell, cx)
    }

    fn picker(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> (Vec<String>, Option<usize>) {
        shell.read_with(cx, |shell, cx| {
            let pick = shell.quick_input.as_ref().unwrap().pick.read(cx);
            let labels = pick.shown_labels().into_iter().map(str::to_owned).collect();
            (labels, pick.active_item())
        })
    }

    fn name(dir: &TempDir) -> String {
        dir.path()
            .file_name()
            .unwrap()
            .to_string_lossy()
            .into_owned()
    }

    #[gpui::test]
    fn ctrl_r_opens_the_folder_before_in_this_window(cx: &mut TestAppContext) {
        let setup = Setup {
            user: tempdir().unwrap(),
            folders: [tempdir().unwrap(), tempdir().unwrap()],
        };
        let (shell, cx) = start(cx, &setup);
        cx.simulate_keystrokes("ctrl-r");
        cx.run_until_parked();
        // This window's folder is first: the keyboard is on the one before.
        let (rows, active) = picker(&shell, cx);
        assert_eq!(rows, [name(&setup.folders[0]), name(&setup.folders[1])]);
        assert_eq!(active, Some(1));
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        let folder = shell.read_with(cx, |shell, _| {
            shell.workspace.as_ref().unwrap().folder.clone()
        });
        assert!(same_path(&folder, setup.folders[1].path()));
        // It is first now, and kept for the next start.
        let kept = shell.read_with(cx, |shell, _| {
            shell
                .store
                .as_ref()
                .unwrap()
                .load_recently_opened()
                .unwrap()
        });
        assert!(same_path(&kept.folders[0], setup.folders[1].path()));
    }

    #[gpui::test]
    fn the_remove_button_takes_a_row_out(cx: &mut TestAppContext) {
        let setup = Setup {
            user: tempdir().unwrap(),
            folders: [tempdir().unwrap(), tempdir().unwrap()],
        };
        let (shell, cx) = start(cx, &setup);
        cx.simulate_keystrokes("ctrl-r");
        cx.run_until_parked();
        // The button of this window's folder does nothing.
        cx.update(|_, cx| shell.update(cx, |shell, cx| shell.recent_button(0, cx)));
        cx.update(|_, cx| shell.update(cx, |shell, cx| shell.recent_button(1, cx)));
        cx.run_until_parked();
        assert_eq!(picker(&shell, cx).0, [name(&setup.folders[0])]);
        let folders = shell.read_with(cx, |shell, _| shell.recently_opened.folders.len());
        assert_eq!(folders, 1);
    }
}
