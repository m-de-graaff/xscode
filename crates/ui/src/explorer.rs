//! The explorer in the side bar: the workspace folder as a tree with the icons of the icon theme,
//! or, without a folder, VS Code's "You have not yet opened a folder." with an Open Folder button
//! (`explorerViewlet.ts`, `emptyView.ts`). A click on a folder opens or closes it, a click on a
//! file opens it in the editor. Changes other programs make show within a second: the folder is
//! watched (`files.watcherExclude`) and the folders that changed are listed again
//! (`explorerService.ts` `onDidRunOperation`/`onDidFilesChange`). The tree is VS Code's: its order (`sort.rs`), what it hides
//! (`exclude.rs`), nested files (`nesting.rs`) and compact folders (`tree.rs`).
//!
//! Sizes from VS Code 1.150.0: the view's title 35 px high, 20 px in, in 11 px capitals
//! (`paneviewlet.css`, `compositepart.css`); the folder's header 22 px (`paneview.css`); rows of
//! 22 px (`explorerView.ts` `ITEM_HEIGHT`), indented 8 px and 8 more per level
//! (`abstractTree.ts`, `workbench.tree.indent`), with a 16 px twistie that has 6 px after it and
//! is drawn 3 px to the right (`tree.css`), then the 16 px icon with 6 px after it
//! (`iconlabel.css`). The empty view's content is 20 px in, each part 13 px (1em) below the last
//! (`views.css`); its button at most 300 px wide, 4 px padding around 18 px of text, rounded 4 px
//! (`button.css`).

mod exclude;
mod nesting;
mod sort;
mod tree;

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use backend::{Backend, ChangeKind, FileChange};
use gpui::{
    App, Context, EventEmitter, FocusHandle, Focusable, IntoElement, MouseButton, Render,
    SharedString, Task, Window, div, prelude::*, px, rgba, svg,
};
use settings::Settings;
use theme::ItemKind;

use crate::active_theme;
use crate::file_icons::{self, ICON_SIZE};
use exclude::Excludes;
use nesting::Nester;
use sort::SortOptions;
use tree::{Row, Tree, View};

const TITLE_HEIGHT: f32 = 35.0;
const TITLE_PADDING: f32 = 20.0;
const HEADER_HEIGHT: f32 = 22.0;
pub const ROW_HEIGHT: f32 = 22.0;
const INDENT: f32 = 8.0;
const TWISTIE_WIDTH: f32 = 16.0;
const TWISTIE_GAP: f32 = 6.0;
/// `tree.css` draws the twistie 3 px right of its place (`transform: translateX(3px)`).
const TWISTIE_SHIFT: f32 = 3.0;
const ICON_GAP: f32 = 6.0;
const SMALL_FONT: f32 = 11.0;
const FONT_SIZE: f32 = 13.0;

/// Names compare as the file system does: without case on Windows.
const IGNORE_CASE: bool = cfg!(windows);

/// Lucide's chevrons (`icons/LICENSE-LUCIDE`), as `editor_folding.rs` draws them.
const CHEVRON_RIGHT: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m9 18 6-6-6-6"/></svg>"##;
const CHEVRON_DOWN: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m6 9 6 6 6-6"/></svg>"##;

const WELCOME_PADDING: f32 = 20.0;
const WELCOME_GAP: f32 = 13.0;
const BUTTON_MAX_WIDTH: f32 = 300.0;
const BUTTON_HEIGHT: f32 = 26.0;
const BUTTON_RADIUS: f32 = 4.0;

/// What the explorer asks of the window.
pub enum ExplorerEvent {
    /// A file was clicked.
    OpenFile(PathBuf),
    /// The Open Folder button was clicked.
    OpenFolder,
    /// Other programs changed files in the folder.
    Changed(Vec<FileChange>),
}

/// The settings the rows follow.
struct Options {
    sort: SortOptions,
    compact: bool,
    nester: Option<Nester>,
    nest_expand: bool,
    excludes: Excludes,
    git_ignore: bool,
    /// `explorer.autoReveal` is not off.
    auto_reveal: bool,
    /// `files.watcherExclude`: what is not watched.
    watcher_exclude: Vec<String>,
}

impl Options {
    fn new(settings: &Settings) -> Self {
        let explorer = &settings.explorer;
        let nesting = &explorer.file_nesting;
        Self {
            sort: SortOptions {
                order: explorer.sort_order,
                lexicographic: explorer.lexicographic,
                reverse: explorer.sort_order_reverse,
            },
            compact: explorer.compact_folders,
            nester: nesting
                .enabled
                .then(|| Nester::new(&nesting.patterns, IGNORE_CASE)),
            nest_expand: nesting.expand,
            excludes: Excludes::new(&settings.files_exclude, IGNORE_CASE),
            git_ignore: explorer.exclude_git_ignore,
            auto_reveal: explorer.auto_reveal != settings::AutoReveal::Off,
            watcher_exclude: settings.watcher_exclude.patterns(),
        }
    }
}

pub struct Explorer {
    backend: Arc<dyn Backend>,
    /// The workspace folder; `None` without one.
    tree: Option<Tree>,
    options: Options,
    /// Folders being listed.
    listing: HashSet<PathBuf>,
    /// Folders that changed while they were being listed: they are listed again after.
    relist: HashSet<PathBuf>,
    /// Watches the folder while it is shown.
    watching: Option<Task<()>>,
    /// Whether to watch. Tests turn it on: the test scheduler takes the watcher's thread for
    /// one it does not know unless the test allows parking.
    watches: bool,
    /// The file in the editor.
    selected: Option<PathBuf>,
    focus: FocusHandle,
}

impl EventEmitter<ExplorerEvent> for Explorer {}

impl Focusable for Explorer {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Explorer {
    pub fn new(backend: Arc<dyn Backend>, cx: &mut Context<Self>) -> Explorer {
        Explorer {
            backend,
            tree: None,
            options: Options::new(&Settings::default()),
            listing: HashSet::new(),
            relist: HashSet::new(),
            watching: None,
            watches: !cfg!(test),
            selected: None,
            focus: cx.focus_handle(),
        }
    }

    /// The folder shown.
    #[cfg(test)]
    pub fn root(&self) -> Option<&Path> {
        self.tree.as_ref().map(Tree::root)
    }

    /// The file in the editor.
    #[cfg(test)]
    pub fn selected(&self) -> Option<&Path> {
        self.selected.as_deref()
    }

    /// Follows the settings: the order, what is hidden, nesting and compact folders.
    pub fn set_settings(&mut self, settings: &Settings, cx: &mut Context<Self>) {
        let git_ignore_on = settings.explorer.exclude_git_ignore && !self.options.git_ignore;
        let options = Options::new(settings);
        let watch_again = options.watcher_exclude != self.options.watcher_exclude;
        self.options = options;
        if watch_again {
            self.watch(cx);
        }
        if git_ignore_on && let Some(tree) = &self.tree {
            // The `.gitignore` files of the folders listed so far.
            let folders: Vec<PathBuf> = self.listed_folders(tree);
            for folder in folders {
                self.read_git_ignore(folder, cx);
            }
        }
        self.list_wanted(cx);
        cx.notify();
    }

    fn listed_folders(&self, tree: &Tree) -> Vec<PathBuf> {
        let mut folders = vec![tree.root().to_owned()];
        folders.extend(
            self.rows()
                .into_iter()
                .filter(|row| row.is_folder && tree.is_listed(&row.path))
                .map(|row| row.path),
        );
        folders
    }

    /// Shows a folder, with the folders below it that were open (`Tree::expanded_relative`), or
    /// none.
    pub fn set_root(&mut self, root: Option<PathBuf>, expanded: &[String], cx: &mut Context<Self>) {
        self.tree = root.map(|root| {
            let mut tree = Tree::new(root);
            tree.restore_expanded(expanded);
            tree
        });
        self.listing.clear();
        self.relist.clear();
        self.selected = None;
        self.watch(cx);
        self.list_wanted(cx);
        cx.notify();
    }

    /// Watches in a test, which has to allow parking.
    #[cfg(test)]
    pub fn watch_in_test(&mut self, cx: &mut Context<Self>) {
        self.watches = true;
        self.watch(cx);
    }

    /// Watches the folder shown, and stops watching the one before.
    fn watch(&mut self, cx: &mut Context<Self>) {
        self.watching = None;
        if !self.watches {
            return;
        }
        let Some(tree) = &self.tree else { return };
        let root = tree.root().to_owned();
        let watch = match self.backend.watch(&root, &self.options.watcher_exclude) {
            Ok(watch) => watch,
            Err(err) => {
                eprintln!("could not watch {}: {err}", root.display());
                return;
            }
        };
        self.watching = Some(cx.spawn(async move |explorer, cx| {
            while let Some(changes) = watch.next().await {
                let done = explorer.update(cx, |explorer, cx| explorer.changed(changes, cx));
                if done.is_err() {
                    break;
                }
            }
        }));
    }

    /// Lists again the folders that other programs changed.
    fn changed(&mut self, changes: Vec<FileChange>, cx: &mut Context<Self>) {
        let Some(tree) = &mut self.tree else { return };
        for folder in tree.apply_changes(&changes) {
            if self.listing.contains(&folder) {
                self.relist.insert(folder);
            } else {
                self.list(folder, cx);
            }
        }
        if self.options.git_ignore {
            for change in &changes {
                let Some(folder) = change.path.parent() else {
                    continue;
                };
                if change
                    .path
                    .file_name()
                    .is_none_or(|name| name != ".gitignore")
                {
                    continue;
                }
                if change.kind == ChangeKind::Deleted {
                    if let Some(tree) = &mut self.tree {
                        tree.ignores.set(folder, None);
                    }
                } else {
                    self.read_git_ignore(folder.to_owned(), cx);
                }
            }
        }
        cx.emit(ExplorerEvent::Changed(changes));
        cx.notify();
    }

    /// The open folders, to keep for the workspace.
    pub fn expanded_relative(&self) -> Vec<String> {
        self.tree
            .as_ref()
            .map(Tree::expanded_relative)
            .unwrap_or_default()
    }

    /// The file in the editor is selected, and with `explorer.autoReveal` shown.
    pub fn show_file(&mut self, path: Option<&Path>, cx: &mut Context<Self>) {
        self.selected = path.map(Path::to_owned);
        if let Some(path) = path
            && let Some(tree) = &self.tree
            && tree.is_listed(path.parent().unwrap_or(path))
            && tree.entry(path).is_none()
            && let Some(folder) = path.parent()
        {
            // A file made since the folder was listed, as by Save As: nothing is watched yet.
            self.list(folder.to_owned(), cx);
        }
        if self.options.auto_reveal
            && let (Some(tree), Some(path)) = (&mut self.tree, path)
            && relative_to(tree.root(), path).is_some()
        {
            tree.reveal(path);
        }
        self.list_wanted(cx);
        cx.notify();
    }

    /// The view of the tree that the settings ask for.
    fn view(&self) -> View<'_> {
        View {
            sort: self.options.sort,
            compact: self.options.compact,
            nester: self.options.nester.as_ref(),
            nest_expand: self.options.nest_expand,
            excludes: &self.options.excludes,
            git_ignore: self.options.git_ignore,
            open_file: self.selected.as_deref(),
        }
    }

    fn rows(&self) -> Vec<Row> {
        self.tree
            .as_ref()
            .map(|tree| tree.rows(&self.view()).rows)
            .unwrap_or_default()
    }

    /// Lists what the rows need.
    fn list_wanted(&mut self, cx: &mut Context<Self>) {
        let Some(tree) = &self.tree else { return };
        let wanted = tree.rows(&self.view()).wanted;
        for folder in wanted {
            self.list(folder, cx);
        }
    }

    /// Reads a folder in the background. A folder that cannot be read shows as empty, and is read
    /// again the next time it is opened.
    fn list(&mut self, folder: PathBuf, cx: &mut Context<Self>) {
        if !self.listing.insert(folder.clone()) {
            return;
        }
        let reply = self.backend.list(&folder);
        let listed = cx.background_spawn(reply);
        cx.spawn(async move |explorer, cx| {
            let listed = listed.await;
            let _ = explorer.update(cx, |explorer, cx| {
                explorer.listing.remove(&folder);
                if explorer.relist.remove(&folder) {
                    explorer.list(folder, cx);
                    return;
                }
                let Ok(entries) = listed else { return };
                let has_git_ignore = entries.iter().any(|entry| entry.name == ".gitignore");
                let Some(tree) = &mut explorer.tree else {
                    return;
                };
                if relative_to(tree.root(), &folder).is_none() {
                    return;
                }
                tree.set_listing(folder.clone(), entries);
                if explorer.options.git_ignore && has_git_ignore {
                    explorer.read_git_ignore(folder, cx);
                }
                explorer.list_wanted(cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// Reads the `.gitignore` of a folder for `explorer.excludeGitIgnore`.
    fn read_git_ignore(&mut self, folder: PathBuf, cx: &mut Context<Self>) {
        let read = cx.background_spawn(self.backend.read(&folder.join(".gitignore")));
        cx.spawn(async move |explorer, cx| {
            let text = read
                .await
                .ok()
                .map(|content| String::from_utf8_lossy(&content.bytes).into_owned());
            let _ = explorer.update(cx, |explorer, cx| {
                if let Some(tree) = &mut explorer.tree {
                    tree.ignores.set(&folder, text.as_deref());
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn click(&mut self, row: &Row, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
        if !row.is_folder {
            cx.emit(ExplorerEvent::OpenFile(row.path.clone()));
        } else {
            self.toggle(row, cx);
        }
        cx.notify();
    }

    /// Opens or closes a folder, the folders that share its row with it, or the files nested
    /// under a file.
    fn toggle(&mut self, row: &Row, cx: &mut Context<Self>) {
        let Some(tree) = &mut self.tree else { return };
        if row.is_folder {
            let folders: Vec<PathBuf> = row.chain.iter().map(|(path, _)| path.clone()).collect();
            tree.set_expanded(&folders, !row.expanded);
        } else if row.expandable {
            tree.toggle_nest(&row.path);
        }
        self.list_wanted(cx);
        cx.notify();
    }
}

fn relative_to(root: &Path, path: &Path) -> Option<PathBuf> {
    backend::relative(root, path)
}

impl Render for Explorer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = active_theme::colors(cx);
        let icons = file_icons::active(cx);
        let focused = self.focus.contains_focused(window, cx);
        // `align-icons-and-twisties` and `hide-arrows` of `explorerView.ts`.
        let file_twistie = !(icons.has_file_icons() && !icons.has_folder_icons());
        let arrows = !icons.hides_explorer_arrows();
        let (selected_bg, selected_fg) = if focused {
            (
                colors.list_active_selection_bg,
                colors.list_active_selection_fg,
            )
        } else {
            (
                colors.list_inactive_selection_bg,
                colors.list_inactive_selection_fg,
            )
        };

        let title = div()
            .flex_none()
            .h(px(TITLE_HEIGHT))
            .pl(px(TITLE_PADDING))
            .flex()
            .items_center()
            .text_size(px(SMALL_FONT))
            .text_color(rgba(colors.side_bar_title_fg))
            .child("EXPLORER");
        let name = match &self.tree {
            Some(tree) => {
                let root = tree.root();
                root.file_name()
                    .map_or_else(|| root.to_string_lossy(), |name| name.to_string_lossy())
                    .into_owned()
            }
            None => "No Folder Opened".to_owned(),
        };
        let header = div()
            .debug_selector(|| "explorer-header".into())
            .flex_none()
            .h(px(HEADER_HEIGHT))
            .pl(px(TWISTIE_WIDTH + 4.0))
            .flex()
            .items_center()
            .bg(rgba(colors.side_bar_section_bg))
            .when(colors.side_bar_section_border & 0xff != 0, |header| {
                header
                    .border_t_1()
                    .border_color(rgba(colors.side_bar_section_border))
            })
            .text_size(px(SMALL_FONT))
            .font_weight(gpui::FontWeight::BOLD)
            .text_color(rgba(colors.side_bar_section_fg))
            .child(SharedString::from(name.to_uppercase()));
        let welcome = self.tree.is_none().then(|| {
            let button = div()
                .id("explorer-open-folder")
                .debug_selector(|| "explorer-open-folder".into())
                .w_full()
                .max_w(px(BUTTON_MAX_WIDTH))
                .h(px(BUTTON_HEIGHT))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(BUTTON_RADIUS))
                .bg(rgba(colors.button_bg))
                .text_color(rgba(colors.button_fg))
                .hover(move |style| style.bg(rgba(colors.button_hover_bg)))
                .cursor_pointer()
                .child("Open Folder")
                .on_click(cx.listener(|_, _, _, cx| cx.emit(ExplorerEvent::OpenFolder)));
            div()
                .px(px(WELCOME_PADDING))
                .flex()
                .flex_col()
                .items_center()
                .text_size(px(FONT_SIZE))
                .child(
                    div()
                        .w_full()
                        .mt(px(WELCOME_GAP))
                        .child("You have not yet opened a folder."),
                )
                .child(
                    div()
                        .w_full()
                        .mt(px(WELCOME_GAP))
                        .flex()
                        .justify_center()
                        .child(button),
                )
        });

        let rows = self.rows().into_iter().map(|row| {
            let selected = self.selected.as_deref() == Some(row.path.as_path());
            let kind = if row.is_folder {
                ItemKind::Folder
            } else {
                ItemKind::File
            };
            let language = (!row.is_folder).then(|| file_icons::language_id(&row.path, None));
            let has_chevron = row.expandable;
            let item = file_icons::describe(&row.path, kind, row.expanded, language);
            let icon = file_icons::icon(&item, window, cx);
            let has_twistie = arrows && (row.is_folder || file_twistie);
            let toggled = row.clone();
            let twistie = has_twistie.then(|| {
                let chevron = has_chevron.then(|| {
                    let shape = if row.expanded {
                        CHEVRON_DOWN
                    } else {
                        CHEVRON_RIGHT
                    };
                    let debug_name: SharedString =
                        format!("explorer-chevron-{}", row.name()).into();
                    svg()
                        .debug_selector(move || debug_name.to_string())
                        .relative()
                        .left(px(TWISTIE_SHIFT))
                        .data(shape.as_bytes())
                        .size(px(ICON_SIZE))
                        .text_color(rgba(colors.side_bar_fg))
                });
                div()
                    .flex_none()
                    .w(px(TWISTIE_WIDTH))
                    .mr(px(TWISTIE_GAP))
                    .flex()
                    .items_center()
                    .justify_center()
                    .children(chevron)
                    .when(!row.is_folder && row.expandable, |twistie| {
                        // A click on a nested file's twistie shows or hides its nests; one on
                        // its name opens it.
                        twistie.on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |explorer, _, window, cx| {
                                cx.stop_propagation();
                                window.focus(&explorer.focus, cx);
                                explorer.toggle(&toggled, cx);
                            }),
                        )
                    })
            });
            let id = SharedString::from(row.path.to_string_lossy().into_owned());
            let name = row.label();
            let indent = INDENT * row.depth as f32;
            let debug_name: SharedString = format!("explorer-row-{name}").into();
            div()
                .id(gpui::ElementId::Name(id))
                .debug_selector(move || debug_name.to_string())
                .flex_none()
                .h(px(ROW_HEIGHT))
                .pl(px(indent))
                .flex()
                .flex_row()
                .items_center()
                .text_size(px(FONT_SIZE))
                .when(selected, |row| {
                    row.bg(rgba(selected_bg))
                        .when(selected_fg & 0xff != 0, |row| {
                            row.text_color(rgba(selected_fg))
                        })
                })
                .when(!selected, |row| {
                    row.hover(move |style| style.bg(rgba(colors.list_hover_bg)))
                })
                .children(twistie)
                .children(icon.map(|icon| div().flex_none().mr(px(ICON_GAP)).child(icon)))
                .child(div().whitespace_nowrap().child(name))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |explorer, _, window, cx| {
                        explorer.click(&row, window, cx);
                    }),
                )
        });

        div()
            .debug_selector(|| "explorer".into())
            .track_focus(&self.focus)
            .size_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .text_color(rgba(colors.side_bar_fg))
            .child(title)
            .child(header)
            .children(welcome)
            .children(rows)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::fs;

    use gpui::{Bounds, Entity, Modifiers, Pixels, TestAppContext, VisualTestContext, size};

    use super::*;

    /// A folder with a file in it, a subfolder, and the explorer showing it with the file open.
    fn explorer(
        cx: &mut TestAppContext,
    ) -> (tempfile::TempDir, Entity<Explorer>, &mut VisualTestContext) {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("src")).unwrap();
        fs::write(dir.path().join("src").join("lib.rs"), "").unwrap();
        fs::write(dir.path().join("README.md"), "").unwrap();
        let file = dir.path().join("README.md");
        let root = dir.path().to_owned();
        let (explorer, cx) = cx.add_window_view(|_, cx| {
            let mut explorer = Explorer::new(Arc::new(backend::LocalBackend), cx);
            explorer.set_root(Some(root), &[], cx);
            explorer.show_file(Some(&file), cx);
            explorer
        });
        cx.simulate_resize(size(px(300.0), px(400.0)));
        cx.run_until_parked();
        (dir, explorer, cx)
    }

    fn bounds(cx: &mut VisualTestContext, name: &'static str) -> Option<Bounds<Pixels>> {
        cx.debug_bounds(name)
    }

    /// Watches the folder, as the app does.
    pub(crate) fn watch(explorer: &Entity<Explorer>, cx: &mut VisualTestContext) {
        cx.executor().allow_parking();
        explorer.update(cx, |explorer, cx| explorer.watch_in_test(cx));
        // The watcher starts on its own thread.
        std::thread::sleep(std::time::Duration::from_millis(300));
    }

    /// Waits for the watcher until `done`, and says how long that took. Fails after 5 s.
    pub(crate) fn until(
        cx: &mut VisualTestContext,
        mut done: impl FnMut(&mut VisualTestContext) -> bool,
    ) -> std::time::Duration {
        let start = std::time::Instant::now();
        loop {
            cx.run_until_parked();
            if done(cx) {
                return start.elapsed();
            }
            assert!(
                start.elapsed() < std::time::Duration::from_secs(5),
                "timed out"
            );
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }

    #[gpui::test]
    fn files_other_programs_make_and_delete_show_within_a_second(cx: &mut TestAppContext) {
        let (dir, explorer, cx) = explorer(cx);
        watch(&explorer, cx);
        fs::write(dir.path().join("new.txt"), "").unwrap();
        let took = until(cx, |cx| bounds(cx, "explorer-row-new.txt").is_some());
        assert!(took < std::time::Duration::from_secs(1), "took {took:?}");
        fs::rename(dir.path().join("new.txt"), dir.path().join("renamed.txt")).unwrap();
        until(cx, |cx| {
            bounds(cx, "explorer-row-renamed.txt").is_some()
                && bounds(cx, "explorer-row-new.txt").is_none()
        });
        fs::remove_file(dir.path().join("renamed.txt")).unwrap();
        until(cx, |cx| bounds(cx, "explorer-row-renamed.txt").is_none());
    }

    #[gpui::test]
    fn a_folder_deleted_by_another_program_goes_with_what_was_open_in_it(cx: &mut TestAppContext) {
        let (dir, explorer, cx) = explorer(cx);
        watch(&explorer, cx);
        let folder = bounds(cx, "explorer-row-src").unwrap();
        cx.simulate_click(folder.center(), Modifiers::none());
        cx.run_until_parked();
        assert!(bounds(cx, "explorer-row-lib.rs").is_some());
        fs::remove_dir_all(dir.path().join("src")).unwrap();
        until(cx, |cx| bounds(cx, "explorer-row-src").is_none());
        assert!(bounds(cx, "explorer-row-lib.rs").is_none());
        // Made again, it is closed.
        fs::create_dir(dir.path().join("src")).unwrap();
        fs::write(dir.path().join("src/lib.rs"), "").unwrap();
        until(cx, |cx| bounds(cx, "explorer-row-src").is_some());
        assert!(bounds(cx, "explorer-row-lib.rs").is_none());
        assert_eq!(
            explorer.read_with(cx, |e, _| e.expanded_relative()),
            Vec::<String>::new()
        );
    }

    #[gpui::test]
    fn a_changed_gitignore_hides_what_it_names(cx: &mut TestAppContext) {
        let (dir, explorer, cx) = explorer(cx);
        let settings = Settings::parse(r#"{ "explorer.excludeGitIgnore": true }"#).unwrap();
        explorer.update(cx, |explorer, cx| explorer.set_settings(&settings, cx));
        cx.run_until_parked();
        watch(&explorer, cx);
        fs::write(
            dir.path().join(".gitignore"),
            "src/
",
        )
        .unwrap();
        until(cx, |cx| bounds(cx, "explorer-row-src").is_none());
        fs::remove_file(dir.path().join(".gitignore")).unwrap();
        until(cx, |cx| bounds(cx, "explorer-row-src").is_some());
    }

    #[gpui::test]
    fn the_folder_is_shown(cx: &mut TestAppContext) {
        let (_dir, _explorer, cx) = explorer(cx);
        let folder = bounds(cx, "explorer-row-src").unwrap();
        let file = bounds(cx, "explorer-row-README.md").unwrap();
        // Below the title and the header, one row each, the folder first.
        assert_eq!(folder.origin.y, px(TITLE_HEIGHT + HEADER_HEIGHT));
        assert_eq!(file.origin.y, folder.origin.y + px(ROW_HEIGHT));
        assert_eq!(folder.size.height, px(ROW_HEIGHT));
        assert!(bounds(cx, "explorer-row-lib.rs").is_none());
    }

    #[gpui::test]
    fn the_twistie_is_moved_3_px_right_as_in_vscode(cx: &mut TestAppContext) {
        let (_dir, _explorer, cx) = explorer(cx);
        let row = bounds(cx, "explorer-row-src").unwrap();
        let chevron = bounds(cx, "explorer-chevron-src").unwrap();
        // `tree.css` moves `.monaco-tl-twistie` with `transform: translateX(3px)`, which leaves
        // the icon where it was.
        assert_eq!(chevron.origin.x, row.origin.x + px(INDENT + TWISTIE_SHIFT));
    }

    #[gpui::test]
    fn a_click_opens_a_folder_and_another_closes_it(cx: &mut TestAppContext) {
        let (_dir, _explorer, cx) = explorer(cx);
        let folder = bounds(cx, "explorer-row-src").unwrap();
        cx.simulate_click(folder.center(), Modifiers::none());
        cx.run_until_parked();
        let inside = bounds(cx, "explorer-row-lib.rs").unwrap();
        assert_eq!(inside.origin.y, folder.origin.y + px(ROW_HEIGHT));
        cx.simulate_click(folder.center(), Modifiers::none());
        cx.run_until_parked();
        assert!(bounds(cx, "explorer-row-lib.rs").is_none());
    }

    #[gpui::test]
    fn a_folder_that_could_not_be_listed_is_listed_again_when_it_is_opened(
        cx: &mut TestAppContext,
    ) {
        let (dir, _explorer, cx) = explorer(cx);
        let src = dir.path().join("src");
        fs::remove_dir_all(&src).unwrap();
        let folder = bounds(cx, "explorer-row-src").unwrap();
        cx.simulate_click(folder.center(), Modifiers::none());
        cx.run_until_parked();
        assert!(bounds(cx, "explorer-row-lib.rs").is_none());
        cx.simulate_click(folder.center(), Modifiers::none());
        fs::create_dir(&src).unwrap();
        fs::write(src.join("lib.rs"), "").unwrap();
        cx.simulate_click(folder.center(), Modifiers::none());
        cx.run_until_parked();
        assert!(bounds(cx, "explorer-row-lib.rs").is_some());
    }

    #[gpui::test]
    fn a_click_on_a_file_asks_to_open_it(cx: &mut TestAppContext) {
        let (dir, explorer, cx) = explorer(cx);
        let opened = std::rc::Rc::new(std::cell::RefCell::new(None));
        let seen = opened.clone();
        cx.update(|_, cx| {
            cx.subscribe(&explorer, move |_, event: &ExplorerEvent, _| {
                if let ExplorerEvent::OpenFile(path) = event {
                    *seen.borrow_mut() = Some(path.clone());
                }
            })
            .detach();
        });
        let file = bounds(cx, "explorer-row-README.md").unwrap();
        cx.simulate_click(file.center(), Modifiers::none());
        assert_eq!(*opened.borrow(), Some(dir.path().join("README.md")));
    }

    #[gpui::test]
    fn compact_folders_share_a_row_and_follow_the_settings(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join("a/b/c")).unwrap();
        fs::write(dir.path().join("a/b/c/x.rs"), "").unwrap();
        fs::write(dir.path().join("Thumbs.db"), "").unwrap();
        fs::write(dir.path().join("main.rs"), "").unwrap();
        let root = dir.path().to_owned();
        let (explorer, cx) = cx.add_window_view(|_, cx| {
            let mut explorer = Explorer::new(Arc::new(backend::LocalBackend), cx);
            explorer.set_root(Some(root), &[], cx);
            explorer
        });
        cx.simulate_resize(size(px(300.0), px(400.0)));
        cx.run_until_parked();
        // `Thumbs.db` is excluded. What is in `a` is not known until it opens, as in VS Code.
        assert!(bounds(cx, "explorer-row-Thumbs.db").is_none());
        let row = bounds(cx, "explorer-row-a").unwrap();
        cx.simulate_click(row.center(), Modifiers::none());
        cx.run_until_parked();
        // `a` and `b` each have one folder in them: one row, open.
        assert!(bounds(cx, "explorer-row-a/b/c").is_some());
        assert!(bounds(cx, "explorer-row-x.rs").is_some());

        let settings = Settings::parse(
            r#"{ "explorer.compactFolders": false, "files.exclude": { "**/Thumbs.db": false } }"#,
        )
        .unwrap();
        explorer.update(cx, |explorer, cx| explorer.set_settings(&settings, cx));
        cx.run_until_parked();
        assert!(bounds(cx, "explorer-row-a").is_some());
        assert!(bounds(cx, "explorer-row-b").is_some());
        assert!(bounds(cx, "explorer-row-Thumbs.db").is_some());
    }
}
