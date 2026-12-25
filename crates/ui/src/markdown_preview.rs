//! The Markdown preview: the blocks of a document (crate `markdown`) drawn with GPUI, as VS Code
//! 1.150.0's `extensions/markdown-language-features` draws them in a web view with
//! `media/markdown.css` and the default styles of
//! `src/vs/workbench/contrib/webview/browser/pre/index.html` (MIT, Copyright (c) Microsoft
//! Corporation). Only the pieces in view are drawn, a top-level block or an item of a top-level
//! list each.

mod blocks;
mod code;
mod images;
mod sync;
mod text;

#[cfg(test)]
mod tests;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use backend::Backend;
use buffer::TextBuffer;
use editor::{EditorOptions, FontOptions, Scrollbar, WordWrap};
use gpui::{
    App, Context, EventEmitter, FocusHandle, Focusable, Font, FontFallbacks, FontFeatures,
    FontStyle, FontWeight, IntoElement, ListAlignment, ListOffset, ListState, MouseButton, Pixels,
    Point, Render, Size, Task, Window, canvas, div, list, point, prelude::*, px, rgba,
};
use markdown::{Align, Block, BlockKind, Inline, Link, Style};
use percent_encoding::percent_decode_str;
use settings::MarkdownPreviewOptions;

use crate::active_theme;
use crate::editor_font::pick_families;
use crate::links::scheme;
use crate::pictures::Picture;

/// `markdown.css`: the space at the left and right of the page.
const SIDE_PADDING: f32 = 26.0;
/// `::-webkit-scrollbar`
const SCROLLBAR_WIDTH: f32 = 10.0;
/// How far below and above the view pieces are laid out.
const OVERDRAW: f32 = 200.0;
/// What one press of an arrow key scrolls, as in a browser.
const LINE_SCROLL: f32 = 40.0;
/// How long after an edit the preview shows it: `#delay`.
const REFRESH_DELAY: Duration = Duration::from_millis(300);

/// A piece of the document that is laid out on its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Piece {
    /// A top-level block.
    Block(usize),
    /// An item of a top-level list: the block, and the item.
    Item(usize, usize),
    /// The space after the text, `body.scrollBeyondLastLine`.
    End,
}

/// The fonts of the page.
struct Fonts {
    body: Font,
    code: Font,
}

/// The text a click or the mouse is on: the piece, and which of its texts.
type TextId = (usize, usize);

/// The narrowest and the widest a column of a table can be.
type Column = (f32, f32);

/// The image a menu is of: `addImageContexts`.
#[derive(Clone)]
pub struct MenuImage {
    /// Its address in the document.
    pub src: String,
    pub picture: Picture,
}

impl MenuImage {
    /// Whether it is a file, and not of the web: `localImage`.
    pub fn is_local(&self) -> bool {
        !matches!(scheme(&self.src).as_deref(), Some("http" | "https"))
    }
}

impl PartialEq for MenuImage {
    fn eq(&self, other: &Self) -> bool {
        self.src == other.src && self.picture.image.id == other.picture.image.id
    }
}

impl std::fmt::Debug for MenuImage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("MenuImage").field(&self.src).finish()
    }
}

/// What the window does for a preview.
#[derive(Debug, Clone, PartialEq)]
pub enum PreviewEvent {
    /// A click on a link: its `href`.
    OpenLink(String),
    /// The user scrolled: the line that is at the top now, from 0.
    Scrolled(f64),
    /// A double click, on this line of the document.
    DoubleClicked(usize),
    /// The menu of an image is asked for, here.
    ImageMenu(MenuImage, Point<Pixels>),
    /// The text changed a moment ago: it is time to show it.
    Refresh,
}

pub struct MarkdownPreview {
    pub focus: FocusHandle,
    backend: Arc<dyn Backend>,
    options: MarkdownPreviewOptions,
    /// `editor.fontFamily`, which code has too.
    code_font: FontOptions,
    /// `editor.wordWrap` is on: the lines of code blocks wrap.
    wrap_code: bool,
    scroll_beyond_last_line: bool,
    /// The text it shows, and the reading of it.
    text: Option<TextBuffer>,
    reading: Option<Task<()>>,
    /// Waits before it shows the text again.
    refreshing: Option<Task<()>>,
    blocks: Rc<Vec<Block>>,
    pieces: Vec<Piece>,
    /// How many `<details>` come before each piece.
    details_before: Vec<usize>,
    list: ListState,
    /// The size of the page, as it was last drawn.
    page: Rc<Cell<Size<Pixels>>>,
    /// Found when first drawn.
    fonts: Option<Rc<Fonts>>,
    /// The columns of the tables, by the table's address.
    columns: RefCell<HashMap<usize, Rc<Vec<Column>>>>,
    images: images::Images,
    code: code::CodeBlocks,
    sync: sync::Sync,
    /// The link under the mouse: its text, and which of the text's links.
    hovered_link: Option<(TextId, usize)>,
    /// The scrollbar's slider being dragged: where the mouse went down, and the scroll then.
    drag: Option<(f32, f32, Scrollbar)>,
}

impl MarkdownPreview {
    /// The images come from `backend`.
    pub fn new(
        backend: Arc<dyn Backend>,
        options: MarkdownPreviewOptions,
        editor: &EditorOptions,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.on_release(Self::forget_images).detach();
        let list = ListState::new(0, ListAlignment::Top, px(OVERDRAW)).measure_all();
        let sync = sync::Sync::default();
        let scrolled = sync.scrolled.clone();
        list.set_scroll_handler(move |_, _, _| scrolled.set(true));
        Self {
            focus: cx.focus_handle(),
            backend,
            options,
            code_font: editor.font.clone(),
            wrap_code: editor.word_wrap != WordWrap::Off,
            scroll_beyond_last_line: editor.scroll_beyond_last_line,
            text: None,
            reading: None,
            refreshing: None,
            blocks: Rc::default(),
            pieces: Vec::new(),
            details_before: Vec::new(),
            list,
            page: Rc::default(),
            fonts: None,
            columns: RefCell::default(),
            images: images::Images::default(),
            code: code::CodeBlocks::default(),
            sync,
            hovered_link: None,
            drag: None,
        }
    }

    /// Shows the blocks of a document. The place on the page stays.
    pub fn set_blocks(&mut self, mut blocks: Vec<Block>, cx: &mut Context<Self>) {
        keep_details(&self.blocks, &mut blocks);
        let before = std::mem::replace(&mut self.blocks, Rc::new(blocks));
        let pieces = std::mem::take(&mut self.pieces);
        self.details_before.clear();
        let mut details = 0;
        for (index, block) in self.blocks.iter().enumerate() {
            match &block.kind {
                BlockKind::List(list) => {
                    for (item, content) in list.items.iter().enumerate() {
                        self.pieces.push(Piece::Item(index, item));
                        self.details_before.push(details);
                        details += count_details(&content.blocks);
                    }
                }
                _ => {
                    self.pieces.push(Piece::Block(index));
                    self.details_before.push(details);
                    details += count_details(std::slice::from_ref(block));
                }
            }
        }
        self.pieces.push(Piece::End);
        self.details_before.push(details);
        self.replace_pieces((&before, &pieces));
        self.sync.above = vec![0.0; self.pieces.len()];
        self.columns.borrow_mut().clear();
        self.forget_parts();
        self.reveal_wanted_id(cx);
        self.hovered_link = None;
        self.load_images(cx);
        self.color_code(cx);
        cx.notify();
    }

    /// Lays out only the pieces that changed, so that the rest stays where it is on the screen.
    fn replace_pieces(&mut self, before: (&[Block], &[Piece])) {
        let now: (&[Block], &[Piece]) = (&self.blocks, &self.pieces);
        let (old, new) = (before.1.len(), now.1.len());
        let same = |a: usize, b: usize| same_piece((before.0, before.1[a]), (now.0, now.1[b]));
        let start = (0..old.min(new)).take_while(|at| same(*at, *at)).count();
        if start == old && start == new {
            return;
        }
        let end = (1..=old.min(new) - start)
            .take_while(|from_end| same(old - from_end, new - from_end))
            .count();
        // The space above the first of those is by what was before it.
        let end = end.saturating_sub(1);
        let top = self.list.logical_scroll_top();
        self.list.splice(start..old - end, new - end - start);
        if top.item_ix == 0 && top.offset_in_item == px(0.0) {
            // At the top it stays there, whatever comes before what was first.
            self.list.scroll_to(top);
        } else if (start..old - end).contains(&top.item_ix) {
            self.list.scroll_to(ListOffset {
                item_ix: top.item_ix.min(new - end - 1),
                offset_in_item: top.offset_in_item,
            });
        }
        // The new ones are measured too. This changes the list itself.
        let _ = self.list.clone().measure_all();
    }

    /// The text changed: `refresh`. Edits that follow each other show together.
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        if self.refreshing.is_none() {
            self.refreshing = Some(cx.spawn(async move |preview, cx| {
                cx.background_executor().timer(REFRESH_DELAY).await;
                // Fails only when the preview is gone.
                let _ = preview.update(cx, |preview, cx| {
                    preview.refreshing = None;
                    cx.emit(PreviewEvent::Refresh);
                });
            }));
        }
    }

    /// Shows a text, read in the background.
    pub fn set_text(&mut self, text: TextBuffer, cx: &mut Context<Self>) {
        self.text = Some(text);
        self.read_text(cx);
    }

    /// The text is on its way: lines and headings to show wait for it.
    pub fn wait_for(&mut self, reading: Task<()>) {
        self.reading = Some(reading);
    }

    fn read_text(&mut self, cx: &mut Context<Self>) {
        let Some(text) = self.text.clone() else {
            return;
        };
        let options = self.options.render;
        self.reading = Some(cx.spawn(async move |preview, cx| {
            let blocks = cx
                .background_spawn(async move { markdown::parse(&text.text(), &options) })
                .await;
            // Fails only when the preview is gone.
            let _ = preview.update(cx, |preview, cx| {
                preview.reading = None;
                preview.set_blocks(blocks, cx);
            });
        }));
    }

    /// `renderFileNotFoundDocument`
    pub fn not_found(&mut self, path: &Path, cx: &mut Context<Self>) {
        let name = path.file_name().unwrap_or(path.as_os_str());
        let message = format!("{} cannot be found", name.to_string_lossy());
        self.text = None;
        self.reading = None;
        let block = Block {
            line: None,
            ids: Vec::new(),
            align: Align::Left,
            kind: BlockKind::Text(vec![Inline::Text(message, Style::default())]),
        };
        self.set_blocks(vec![block], cx);
    }

    /// The settings changed.
    pub fn set_options(
        &mut self,
        options: &MarkdownPreviewOptions,
        editor: &EditorOptions,
        cx: &mut Context<Self>,
    ) {
        let read = options.render != self.options.render;
        self.options = options.clone();
        self.code_font = editor.font.clone();
        self.wrap_code = editor.word_wrap != WordWrap::Off;
        self.scroll_beyond_last_line = editor.scroll_beyond_last_line;
        self.fonts = None;
        self.columns.borrow_mut().clear();
        self.forget_parts();
        self.list.remeasure();
        if read {
            self.read_text(cx);
        }
        cx.notify();
    }

    pub fn scroll_to_top(&mut self, cx: &mut Context<Self>) {
        self.forget_line();
        self.list.scroll_to(ListOffset {
            item_ix: 0,
            offset_in_item: px(0.0),
        });
        cx.notify();
    }

    /// Opens or closes a `<details>`, the `ordinal`th of the document.
    fn toggle_details(&mut self, ordinal: usize, cx: &mut Context<Self>) {
        let blocks = Rc::make_mut(&mut self.blocks);
        let mut left = ordinal;
        each_details(blocks, &mut |details| {
            if left == 0 {
                details.open = !details.open;
            }
            left = left.wrapping_sub(1);
        });
        self.columns.borrow_mut().clear();
        self.forget_parts();
        self.list.remeasure();
        cx.notify();
    }

    /// The mouse is on a link, or on none.
    fn hover_link(&mut self, link: Option<(TextId, usize)>, cx: &mut Context<Self>) {
        if self.hovered_link != link {
            self.hovered_link = link;
            cx.notify();
        }
    }

    fn open_link(&mut self, link: &Link, _window: &mut Window, cx: &mut Context<Self>) {
        if let Some(id) = link.href.strip_prefix('#') {
            let id = percent_decode_str(id).decode_utf8_lossy().into_owned();
            self.reveal_id(id, cx);
            return;
        }
        cx.emit(PreviewEvent::OpenLink(link.href.clone()));
    }

    fn fonts(&mut self, window: &Window) -> Rc<Fonts> {
        self.fonts
            .get_or_insert_with(|| {
                let installed = window.text_system().all_font_names();
                let font = |families: Vec<String>, fallback: &str| {
                    let (family, fallbacks) = pick_families(&families, &installed, fallback);
                    Font {
                        family: family.into(),
                        features: FontFeatures::default(),
                        fallbacks: Some(FontFallbacks::from_fonts(fallbacks)),
                        weight: FontWeight::NORMAL,
                        style: FontStyle::Normal,
                    }
                };
                let named = self.options.font_family.split(',');
                let body = named
                    .map(|name| name.trim().trim_matches(['"', '\'']).to_owned())
                    .filter(|name| !name.is_empty())
                    .collect();
                Rc::new(Fonts {
                    body: font(body, "Segoe UI"),
                    code: font(self.code_font.families(), "Consolas"),
                })
            })
            .clone()
    }

    /// Scrolls by a distance.
    pub fn scroll_by(&mut self, distance: f32, cx: &mut Context<Self>) {
        self.user_scrolls();
        self.scroll_to_offset(self.scroll_top() + distance, cx);
    }

    /// How far the page is scrolled.
    fn scroll_top(&self) -> f32 {
        -self.list.scroll_px_offset_for_scrollbar().y.as_f32()
    }

    fn scroll_to_offset(&mut self, top: f32, cx: &mut Context<Self>) {
        let max = self.list.max_offset_for_scrollbar().y.as_f32();
        let top = top.clamp(0.0, max.max(0.0));
        self.list
            .set_offset_from_scrollbar(point(px(0.0), px(-top)));
        cx.notify();
    }

    /// The keys that scroll a page in a browser.
    fn key_down(
        &mut self,
        event: &gpui::KeyDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let page = self.page.get().height.as_f32() * 0.875;
        let modifiers = event.keystroke.modifiers;
        if modifiers.control || modifiers.alt || modifiers.platform {
            return;
        }
        let distance = match event.keystroke.key.as_str() {
            "up" => -LINE_SCROLL,
            "down" => LINE_SCROLL,
            "pageup" => -page,
            "pagedown" => page,
            "space" if modifiers.shift => -page,
            "space" => page,
            "home" => f32::MIN,
            "end" => f32::MAX,
            _ => return,
        };
        cx.stop_propagation();
        self.scroll_by(distance, cx);
    }

    fn render_scrollbar(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let colors = active_theme::colors(cx);
        let height = self.page.get().height.as_f32();
        let max = self.list.max_offset_for_scrollbar().y.as_f32();
        let bar = Scrollbar::new(
            height.into(),
            (height + max).into(),
            self.scroll_top().into(),
            0.0,
        )?;
        let color = if self.drag.is_some() {
            colors.scrollbar_slider_active
        } else {
            colors.scrollbar_slider
        };
        let slider = div()
            .absolute()
            .left_0()
            .w_full()
            .top(px(bar.slider_position() as f32))
            .h(px(bar.slider_size() as f32))
            .bg(rgba(color))
            .hover(move |style| style.bg(rgba(colors.scrollbar_slider_hover)));
        let track = div()
            .id("markdown-scrollbar")
            .debug_selector(|| "markdown-scrollbar".into())
            .absolute()
            .top_0()
            .right_0()
            .w(px(SCROLLBAR_WIDTH))
            .h_full()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |preview, event: &gpui::MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    let top = preview.list.viewport_bounds().origin.y;
                    let offset = f64::from((event.position.y - top).as_f32());
                    let slider = bar.slider_position();
                    if offset < slider || offset >= slider + bar.slider_size() {
                        preview.user_scrolls();
                        preview.scroll_to_offset(bar.position_for_click(offset) as f32, cx);
                    }
                    preview.drag = Some((event.position.y.as_f32(), preview.scroll_top(), bar));
                    cx.notify();
                }),
            )
            .child(slider);
        Some(track)
    }
}

/// Whether two pieces look the same.
fn same_piece(left: (&[Block], Piece), right: (&[Block], Piece)) -> bool {
    match (left.1, right.1) {
        (Piece::Block(a), Piece::Block(b)) => left.0[a].same(&right.0[b]),
        (Piece::Item(a, item), Piece::Item(b, other)) => {
            match (&left.0[a].kind, &right.0[b].kind) {
                (BlockKind::List(a), BlockKind::List(b)) => {
                    a.start.is_some() == b.start.is_some() && a.items[item].same(&b.items[other])
                }
                _ => false,
            }
        }
        (Piece::End, Piece::End) => true,
        _ => false,
    }
}

/// The `<details>` in these blocks, in the order of the document.
fn each_details(blocks: &mut [Block], act: &mut dyn FnMut(&mut markdown::Details)) {
    for block in blocks {
        match &mut block.kind {
            BlockKind::Quote(blocks) => each_details(blocks, act),
            BlockKind::List(list) => {
                for item in &mut list.items {
                    each_details(&mut item.blocks, act);
                }
            }
            BlockKind::Table(table) => {
                for cell in table.rows.iter_mut().flat_map(|row| &mut row.cells) {
                    each_details(&mut cell.blocks, act);
                }
            }
            BlockKind::Details(details) => {
                act(details);
                each_details(&mut details.summary, act);
                each_details(&mut details.blocks, act);
            }
            _ => {}
        }
    }
}

fn count_details(blocks: &[Block]) -> usize {
    blocks
        .iter()
        .map(|block| match &block.kind {
            BlockKind::Quote(blocks) => count_details(blocks),
            BlockKind::List(list) => list
                .items
                .iter()
                .map(|item| count_details(&item.blocks))
                .sum(),
            BlockKind::Table(table) => table
                .rows
                .iter()
                .flat_map(|row| &row.cells)
                .map(|cell| count_details(&cell.blocks))
                .sum(),
            BlockKind::Details(details) => {
                1 + count_details(&details.summary) + count_details(&details.blocks)
            }
            _ => 0,
        })
        .sum()
}

/// What the user opened stays open while the text changes, as `morphdom` keeps it: as long as
/// there are as many `<details>` as before.
fn keep_details(before: &[Block], blocks: &mut [Block]) {
    let count = count_details(before);
    if count == 0 || count != count_details(blocks) {
        return;
    }
    let mut open = Vec::with_capacity(count);
    each_details(&mut before.to_vec(), &mut |details| open.push(details.open));
    let mut open = open.into_iter();
    each_details(blocks, &mut |details| {
        details.open = open.next().unwrap_or(details.open);
    });
}

impl EventEmitter<PreviewEvent> for MarkdownPreview {}

impl Focusable for MarkdownPreview {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for MarkdownPreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.fonts(window);
        self.check_theme(cx);
        let colors = active_theme::colors(cx);
        let page = self.page.clone();
        let preview = cx.weak_entity();
        div()
            .id("markdown-preview")
            .debug_selector(|| "markdown-preview".into())
            .key_context("markdownPreviewFocus")
            .track_focus(&self.focus)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|preview, event: &gpui::MouseDownEvent, window, cx| {
                    window.focus(&preview.focus, cx);
                    if event.click_count == 2 {
                        preview.double_clicked(event.position.y, cx);
                    }
                }),
            )
            .on_key_down(cx.listener(Self::key_down))
            .when(self.drag.is_some(), |page| {
                page.on_mouse_move(cx.listener(|preview, event: &gpui::MouseMoveEvent, _, cx| {
                    let Some((y, top, bar)) = preview.drag else {
                        return;
                    };
                    let moved = bar.distance_for_drag((event.position.y.as_f32() - y).into());
                    preview.user_scrolls();
                    preview.scroll_to_offset(top + moved as f32, cx);
                }))
                .on_mouse_up(
                    MouseButton::Left,
                    cx.listener(|preview, _, _, cx| {
                        preview.drag = None;
                        cx.notify();
                    }),
                )
                .on_mouse_up_out(
                    MouseButton::Left,
                    cx.listener(|preview, _, _, cx| {
                        preview.drag = None;
                        cx.notify();
                    }),
                )
            })
            .relative()
            .size_full()
            .overflow_hidden()
            .bg(rgba(colors.editor_bg))
            .text_color(rgba(colors.editor_fg))
            // Before the pieces: they are laid out when the list is, right after this.
            .child(
                canvas(move |bounds, _, _| page.set(bounds.size), |_, _, _, _| {})
                    .absolute()
                    .size_full(),
            )
            .child(
                list(self.list.clone(), cx.processor(Self::render_piece))
                    .size_full()
                    .into_any_element(),
            )
            .children(self.render_scrollbar(cx))
            .child(
                canvas(
                    move |_, _, cx| {
                        cx.defer(move |cx| {
                            // Fails only when the preview is gone.
                            let _ = preview.update(cx, |preview, cx| {
                                if preview.wants_drawn() {
                                    preview.drawn(cx);
                                }
                            });
                        });
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            )
    }
}
