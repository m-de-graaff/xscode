//! A first explorer in the side bar, until the real one comes in P21: the folder of the file that
//! was opened, as a tree with the icons of the icon theme. A click on a folder opens or closes it,
//! a click on a file opens it in the editor. Nothing is watched, renamed or moved yet.
//!
//! Sizes from VS Code 1.150.0 with Modern UI (`contrib/modernUI/browser/media/padding.css`,
//! `paneHeaders.css` and `fontRamp.css`): the view's title 32 px high, 12 px in, in 12 px
//! semi-bold with each word capitalized; the folder's header 28 px, 4 px in from the sides, also
//! capitalized; rows of 22 px (`explorerView.ts` `ITEM_HEIGHT`), 4 px in from the sides with
//! 4 px corners, their content indented 8 px and 8 more per level
//! (`abstractTree.ts`, `workbench.tree.indent`), with a 16 px twistie that has 6 px after it and
//! is drawn 3 px to the right (`tree.css`), then the 16 px icon with 6 px after it
//! (`iconlabel.css`). Folders come first, then files, each by name as `compareFileNamesDefault`
//! sorts them (`explorer.sortOrder` `default`).

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use backend::{Backend, DirEntry};
use gpui::{
    App, Context, EventEmitter, FocusHandle, Focusable, IntoElement, MouseButton, Render,
    SharedString, Window, div, prelude::*, px, rgba, svg,
};
use theme::ItemKind;

use crate::active_theme;
use crate::file_icons::{self, ICON_SIZE};

const TITLE_HEIGHT: f32 = 32.0;
/// The title's 4 px and the label's 8.
const TITLE_PADDING: f32 = 12.0;
const TITLE_FONT: f32 = 12.0;
const HEADER_HEIGHT: f32 = 28.0;
/// What the headers and rows keep from the sides of the side bar.
const INSET: f32 = 4.0;
const ROW_RADIUS: f32 = 4.0;
pub const ROW_HEIGHT: f32 = 22.0;
const INDENT: f32 = 8.0;
const TWISTIE_WIDTH: f32 = 16.0;
const TWISTIE_GAP: f32 = 6.0;
/// `tree.css` draws the twistie 3 px right of its place (`transform: translateX(3px)`).
const TWISTIE_SHIFT: f32 = 3.0;
const ICON_GAP: f32 = 6.0;
const FONT_SIZE: f32 = 13.0;

/// Lucide's chevrons (`icons/LICENSE-LUCIDE`), as `editor_folding.rs` draws them.
const CHEVRON_RIGHT: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m9 18 6-6-6-6"/></svg>"##;
const CHEVRON_DOWN: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m6 9 6 6 6-6"/></svg>"##;

/// A file was clicked.
pub struct OpenFile(pub PathBuf);

pub struct Explorer {
    backend: Arc<dyn Backend>,
    /// The folder shown; `None` until a file is open.
    root: Option<PathBuf>,
    /// What each listed folder has, sorted.
    children: HashMap<PathBuf, Vec<DirEntry>>,
    /// The open folders, the root always among them.
    expanded: HashSet<PathBuf>,
    /// The file in the editor.
    selected: Option<PathBuf>,
    focus: FocusHandle,
}

impl EventEmitter<OpenFile> for Explorer {}

impl Focusable for Explorer {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

/// A row of the tree.
struct Row {
    path: PathBuf,
    name: String,
    depth: usize,
    is_folder: bool,
    expanded: bool,
}

impl Explorer {
    pub fn new(backend: Arc<dyn Backend>, cx: &mut Context<Self>) -> Explorer {
        Explorer {
            backend,
            root: None,
            children: HashMap::new(),
            expanded: HashSet::new(),
            selected: None,
            focus: cx.focus_handle(),
        }
    }

    /// The folder shown.
    #[cfg(test)]
    pub fn root(&self) -> Option<&Path> {
        self.root.as_deref()
    }

    /// The file in the editor.
    #[cfg(test)]
    pub fn selected(&self) -> Option<&Path> {
        self.selected.as_deref()
    }

    /// The file in the editor is selected. A file outside the folder shown shows its own folder.
    pub fn show_file(&mut self, path: Option<&Path>, cx: &mut Context<Self>) {
        self.selected = path.map(Path::to_owned);
        if let Some(folder) = path.and_then(Path::parent)
            && self
                .root
                .as_deref()
                .is_none_or(|root| !path.unwrap().starts_with(root))
        {
            self.root = Some(folder.to_owned());
            self.children.clear();
            self.expanded = HashSet::from([folder.to_owned()]);
            self.list(folder.to_owned(), cx);
        } else if let Some(folder) = path.and_then(Path::parent)
            && let Some(entries) = self.children.get(folder)
            && !entries
                .iter()
                .any(|entry| Some(entry.name.as_ref()) == path.and_then(Path::file_name))
        {
            // A file made since the folder was listed, as by Save As: nothing is watched yet.
            self.list(folder.to_owned(), cx);
        }
        cx.notify();
    }

    /// Reads a folder in the background. A folder that cannot be read shows as empty, and is read
    /// again the next time it is opened.
    fn list(&mut self, folder: PathBuf, cx: &mut Context<Self>) {
        let reply = self.backend.list(&folder);
        let listed = cx.background_spawn(reply);
        cx.spawn(async move |explorer, cx| {
            let Ok(mut entries) = listed.await else {
                return;
            };
            entries.sort_by(compare);
            let _ = explorer.update(cx, |explorer, cx| {
                explorer.children.insert(folder, entries);
                cx.notify();
            });
        })
        .detach();
    }

    fn click(&mut self, row: &Row, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
        if !row.is_folder {
            cx.emit(OpenFile(row.path.clone()));
        } else if !self.expanded.remove(&row.path) {
            self.expanded.insert(row.path.clone());
            if !self.children.contains_key(&row.path) {
                self.list(row.path.clone(), cx);
            }
        }
        cx.notify();
    }

    /// The rows in view: what is in the root, and in each open folder below it.
    fn rows(&self) -> Vec<Row> {
        let mut rows = Vec::new();
        if let Some(root) = &self.root {
            self.add_rows(root, 1, &mut rows);
        }
        rows
    }

    fn add_rows(&self, folder: &Path, depth: usize, rows: &mut Vec<Row>) {
        for entry in self.children.get(folder).into_iter().flatten() {
            let path = folder.join(&entry.name);
            let expanded = entry.is_folder && self.expanded.contains(&path);
            rows.push(Row {
                path: path.clone(),
                name: entry.name.clone(),
                depth,
                is_folder: entry.is_folder,
                expanded,
            });
            if expanded {
                self.add_rows(&path, depth + 1, rows);
            }
        }
    }
}

/// CSS's `text-transform: capitalize`: the first letter of each word in capitals.
fn capitalize(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut start = true;
    for c in text.chars() {
        if start && c.is_alphabetic() {
            out.extend(c.to_uppercase());
        } else {
            out.push(c);
        }
        start = c.is_whitespace();
    }
    out
}

/// Folders first, then by name as `comparers.ts`' `compareFileNamesDefault`: case ignored, runs
/// of digits by value; names that are still equal by their text.
fn compare(a: &DirEntry, b: &DirEntry) -> Ordering {
    b.is_folder
        .cmp(&a.is_folder)
        .then_with(|| compare_names(&a.name, &b.name))
        .then_with(|| a.name.cmp(&b.name))
}

fn compare_names(a: &str, b: &str) -> Ordering {
    let (mut a, mut b) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (a.peek().copied(), b.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                let number = |chars: &mut std::iter::Peekable<std::str::Chars>| {
                    let mut digits = String::new();
                    while let Some(c) = chars.peek().filter(|c| c.is_ascii_digit()) {
                        digits.push(*c);
                        chars.next();
                    }
                    digits
                };
                let (x, y) = (number(&mut a), number(&mut b));
                let (x_value, y_value) = (x.trim_start_matches('0'), y.trim_start_matches('0'));
                let order = x_value
                    .len()
                    .cmp(&y_value.len())
                    .then_with(|| x_value.cmp(y_value));
                if order != Ordering::Equal {
                    return order;
                }
            }
            (Some(x), Some(y)) => {
                let order = x.to_lowercase().cmp(y.to_lowercase());
                if order != Ordering::Equal {
                    return order;
                }
                a.next();
                b.next();
            }
        }
    }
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
            .text_size(px(TITLE_FONT))
            .font_weight(gpui::FontWeight::SEMIBOLD)
            .text_color(rgba(colors.side_bar_title_fg))
            .child("Explorer");
        let header = self.root.as_ref().map(|root| {
            let name = root
                .file_name()
                .map_or_else(|| root.to_string_lossy(), |name| name.to_string_lossy());
            div()
                .debug_selector(|| "explorer-header".into())
                .flex_none()
                .h(px(HEADER_HEIGHT))
                .mx(px(INSET))
                .pl(px(TWISTIE_WIDTH + 4.0))
                .rounded(px(ROW_RADIUS))
                .flex()
                .items_center()
                .bg(rgba(colors.side_bar_section_bg))
                .when(colors.side_bar_section_border & 0xff != 0, |header| {
                    header
                        .border_t_1()
                        .border_color(rgba(colors.side_bar_section_border))
                })
                .text_size(px(TITLE_FONT))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(rgba(colors.side_bar_section_fg))
                .child(SharedString::from(capitalize(&name)))
        });

        let rows = self.rows().into_iter().map(|row| {
            let selected = self.selected.as_deref() == Some(row.path.as_path());
            let kind = if row.is_folder {
                ItemKind::Folder
            } else {
                ItemKind::File
            };
            let language = (!row.is_folder).then(|| file_icons::language_id(&row.path, None));
            let item = file_icons::describe(&row.path, kind, row.expanded, language);
            let icon = file_icons::icon(&item, window, cx);
            let has_twistie = arrows && (row.is_folder || file_twistie);
            let twistie = has_twistie.then(|| {
                let chevron = row.is_folder.then(|| {
                    let shape = if row.expanded {
                        CHEVRON_DOWN
                    } else {
                        CHEVRON_RIGHT
                    };
                    let debug_name: SharedString = format!("explorer-chevron-{}", row.name).into();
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
            });
            let id = SharedString::from(row.path.to_string_lossy().into_owned());
            let name = row.name.clone();
            let indent = INDENT * row.depth as f32;
            let debug_name: SharedString = format!("explorer-row-{name}").into();
            div()
                .id(gpui::ElementId::Name(id))
                .debug_selector(move || debug_name.to_string())
                .flex_none()
                .h(px(ROW_HEIGHT))
                .mx(px(INSET))
                .rounded(px(ROW_RADIUS))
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
            .children(header)
            .children(rows)
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use gpui::{Bounds, Entity, Modifiers, Pixels, TestAppContext, VisualTestContext, size};

    use super::*;

    fn entry(name: &str, is_folder: bool) -> DirEntry {
        DirEntry {
            name: name.into(),
            is_folder,
        }
    }

    #[test]
    fn titles_capitalize_each_word() {
        assert_eq!(capitalize("my project"), "My Project");
        assert_eq!(capitalize("xscode-main"), "Xscode-main");
    }

    #[test]
    fn folders_come_first_then_names_with_numbers_by_value() {
        let mut entries = [
            entry("b.txt", false),
            entry("file10.rs", false),
            entry("src", true),
            entry("A.md", false),
            entry("file9.rs", false),
            entry(".git", true),
        ];
        entries.sort_by(compare);
        let names: Vec<_> = entries.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(
            names,
            [".git", "src", "A.md", "b.txt", "file9.rs", "file10.rs"]
        );
    }

    /// A folder with a file in it, a subfolder, and the explorer showing the file.
    fn explorer(
        cx: &mut TestAppContext,
    ) -> (tempfile::TempDir, Entity<Explorer>, &mut VisualTestContext) {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("src")).unwrap();
        fs::write(dir.path().join("src").join("lib.rs"), "").unwrap();
        fs::write(dir.path().join("README.md"), "").unwrap();
        let file = dir.path().join("README.md");
        let (explorer, cx) = cx.add_window_view(|_, cx| {
            let mut explorer = Explorer::new(Arc::new(backend::LocalBackend), cx);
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

    #[gpui::test]
    fn the_folder_of_the_open_file_is_shown(cx: &mut TestAppContext) {
        let (_dir, _explorer, cx) = explorer(cx);
        let folder = bounds(cx, "explorer-row-src").unwrap();
        let file = bounds(cx, "explorer-row-README.md").unwrap();
        // Below the title and the header, one row each, the folder first.
        assert_eq!(folder.origin.y, px(TITLE_HEIGHT + HEADER_HEIGHT));
        assert_eq!(file.origin.y, folder.origin.y + px(ROW_HEIGHT));
        assert_eq!(folder.size.height, px(ROW_HEIGHT));
        // 4 px in from each side of the 300 px side bar.
        assert_eq!(folder.origin.x, px(INSET));
        assert_eq!(folder.size.width, px(300.0 - 2.0 * INSET));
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
            cx.subscribe(&explorer, move |_, event: &OpenFile, _| {
                *seen.borrow_mut() = Some(event.0.clone());
            })
            .detach();
        });
        let file = bounds(cx, "explorer-row-README.md").unwrap();
        cx.simulate_click(file.center(), Modifiers::none());
        assert_eq!(*opened.borrow(), Some(dir.path().join("README.md")));
    }
}
