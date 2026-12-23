//! Which line of the document is where on the page, so that the preview and the text scroll
//! together, as VS Code 1.150.0's `extensions/markdown-language-features/preview-src/index.ts`,
//! `scroll-sync.ts` and `activeLineMarker.ts` do (MIT, Copyright (c) Microsoft Corporation).

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;

use gpui::{
    AnyElement, Context, ListOffset, Pixels, SharedString, canvas, div, prelude::*, px, rgba,
};
use markdown::{Block, BlockKind, Drawn, Lines, line_at, line_of_id, offset_of};

use super::blocks::Painter;
use super::{MarkdownPreview, Piece, PreviewEvent, code};

/// `.code-active-line:before` and `.code-line:hover:before`: the bar left of a block.
const BAR_WIDTH: f32 = 3.0;
pub(super) const BAR_LEFT: f32 = -12.0;
/// The same of an item of a list, left of its bullet.
pub(super) const ITEM_BAR_LEFT: f32 = -30.0;
/// How often a line is looked for before its place is taken as it is: it is not drawn yet, or
/// what is above it changed its height.
const TRIES: usize = 4;

/// The parts of a piece as they were last drawn, from its top.
#[derive(Clone, Default)]
struct Parts {
    page_width: f32,
    top: f32,
    parts: Vec<Drawn>,
}

#[derive(Default)]
pub(super) struct Sync {
    drawn: Rc<std::cell::RefCell<HashMap<usize, Parts>>>,
    /// The space above what is in each piece.
    pub above: Vec<f32>,
    /// The line that was last at the top: `#line`.
    line: Option<f64>,
    /// A line to show at the top once it is known where it is, and how often that was tried.
    revealing: Option<(f64, usize)>,
    /// The user went there, by a link in the page: the text goes too.
    followed: bool,
    /// A heading or an anchor to show once the text is read.
    wanted_id: Option<String>,
    /// The user scrolled here, and the text does not know it yet.
    unseen: Option<f64>,
    /// The user scrolled since the last frame.
    pub scrolled: Rc<Cell<bool>>,
    /// The line of the cursor in the text.
    selected: Option<usize>,
    /// The part it is in: the piece, and which of the piece's parts.
    active: Option<(usize, usize)>,
}

/// The lines of the parts of these blocks, in the order they are drawn.
fn part_lines(blocks: &[Block], act: &mut dyn FnMut(usize)) {
    for block in blocks {
        // The first item of a list has the list's line.
        if !matches!(block.kind, BlockKind::List(_)) {
            block.line.into_iter().for_each(&mut *act);
        }
        match &block.kind {
            BlockKind::Quote(blocks) => part_lines(blocks, act),
            BlockKind::List(list) => {
                for item in &list.items {
                    item.line.into_iter().for_each(&mut *act);
                    part_lines(&item.blocks, act);
                }
            }
            BlockKind::Table(table) => {
                for row in &table.rows {
                    row.line.into_iter().for_each(&mut *act);
                    for cell in &row.cells {
                        part_lines(&cell.blocks, act);
                    }
                }
            }
            BlockKind::Details(details) => {
                part_lines(&details.summary, act);
                if details.open {
                    part_lines(&details.blocks, act);
                }
            }
            _ => {}
        }
    }
}

impl MarkdownPreview {
    /// The first line of a piece.
    fn piece_line(&self, piece: usize) -> Option<usize> {
        match *self.pieces.get(piece)? {
            Piece::Block(block) => self.blocks[block].line,
            Piece::Item(block, item) => match &self.blocks[block].kind {
                BlockKind::List(list) => list.items[item].line,
                _ => None,
            },
            Piece::End => None,
        }
    }

    /// What was drawn is not where it was.
    pub(super) fn forget_parts(&mut self) {
        self.sync.drawn.borrow_mut().clear();
        self.mark_selected();
    }

    /// Whether the parts of a piece are known, at the width the page has.
    fn was_drawn(&self, piece: usize) -> bool {
        let width = self.page.get().width.as_f32();
        let drawn = self.sync.drawn.borrow();
        drawn
            .get(&piece)
            .is_some_and(|parts| parts.page_width == width)
    }

    /// The tops of pieces on the whole page, and their heights. `None` before they are measured.
    fn piece_bounds(&self, pieces: &[usize]) -> Option<Vec<(f32, f32)>> {
        // The list knows only where the pieces below the scroll position are.
        let before = self.list.logical_scroll_top();
        self.list.scroll_to(ListOffset {
            item_ix: 0,
            offset_in_item: px(0.0),
        });
        let top = self.list.viewport_bounds().top();
        let bounds = pieces
            .iter()
            .map(|piece| {
                let bounds = self.list.bounds_for_item(*piece)?;
                Some(((bounds.top() - top).as_f32(), bounds.size.height.as_f32()))
            })
            .collect();
        self.list.scroll_to(before);
        bounds
    }

    /// The parts of these pieces on the whole page. A piece that was not drawn has one part, all
    /// of it.
    fn parts(&self, pieces: &[usize]) -> Option<Vec<Drawn>> {
        let bounds = self.piece_bounds(pieces)?;
        let drawn = self.sync.drawn.borrow();
        let width = self.page.get().width.as_f32();
        let mut parts = Vec::new();
        for (piece, (top, height)) in pieces.iter().zip(bounds) {
            match drawn.get(piece).filter(|parts| parts.page_width == width) {
                Some(of) => parts.extend(of.parts.iter().map(|part| Drawn {
                    top: part.top + top,
                    ..*part
                })),
                None => {
                    let above = self.sync.above.get(*piece).copied().unwrap_or(0.0);
                    parts.extend(self.piece_line(*piece).map(|line| Drawn {
                        line,
                        top: top + above,
                        height: height - above,
                        ..Drawn::default()
                    }));
                }
            }
        }
        Some(parts)
    }

    /// The nearest piece with a line, before or after one.
    fn piece_with_line(&self, mut pieces: impl Iterator<Item = usize>) -> Option<usize> {
        pieces.find(|piece| self.piece_line(*piece).is_some())
    }

    /// `getEditorLineNumberForPageOffset`: the line at a height of the page.
    fn line_at_offset(&self, offset: f32) -> Option<f64> {
        let from = self.scroll_top();
        let top = self.list.logical_scroll_top().item_ix;
        // Where the offset is: at the top of the view, or below it.
        let mut at = top;
        while at + 1 < self.pieces.len() {
            let (start, _) = *self.piece_bounds(&[at + 1])?.first()?;
            if start > offset.max(from) {
                break;
            }
            at += 1;
        }
        let before = self.piece_with_line((0..at).rev());
        let after = self.piece_with_line(at + 1..self.pieces.len());
        let pieces: Vec<usize> = before.into_iter().chain([at]).chain(after).collect();
        line_at(&self.parts(&pieces)?, offset)
    }

    /// The line at the top of the view.
    pub(super) fn top_line(&self) -> Option<f64> {
        self.line_at_offset(self.scroll_top())
    }

    /// `scrollTo`: shows this line of the document at the top, as the text does.
    pub fn reveal_line(&mut self, line: f64, cx: &mut Context<Self>) {
        self.sync.line = Some(line);
        if self.options.scroll_preview_with_editor {
            self.sync.revealing = Some((line, 0));
            self.go_to_revealed(cx);
            cx.notify();
        }
    }

    /// Shows the heading or the anchor with this id at the top, as a browser does with `#id`. The
    /// text that is being read can have it.
    pub fn reveal_id(&mut self, id: String, cx: &mut Context<Self>) {
        self.sync.wanted_id = Some(id);
        if self.reading.is_none() {
            self.reveal_wanted_id(cx);
        }
    }

    pub(super) fn reveal_wanted_id(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.sync.wanted_id.take() else {
            return;
        };
        let line = match line_of_id(&self.blocks, &id) {
            Some(line) => line as f64,
            None if id.is_empty() || id.eq_ignore_ascii_case("top") => 0.0,
            None => return,
        };
        self.sync.revealing = Some((line, 0));
        self.sync.followed = true;
        self.go_to_revealed(cx);
        cx.notify();
    }

    /// `scrollToRevealSourceLine`
    fn go_to_revealed(&mut self, cx: &mut Context<Self>) {
        let Some((line, tries)) = self.sync.revealing else {
            return;
        };
        // The text is still being read, or was never drawn.
        if self.reading.is_some() || self.pieces.is_empty() || self.page.get().height == px(0.0) {
            return;
        }
        if line <= 0.0 {
            self.sync.revealing = None;
            self.arrived();
            self.scroll_to_offset(0.0, cx);
            return;
        }
        let last = self.pieces.len();
        let at = (0..last)
            .take_while(|piece| {
                self.piece_line(*piece)
                    .is_none_or(|start| start as f64 <= line.floor())
            })
            .filter(|piece| self.piece_line(*piece).is_some())
            .last();
        let after = self.piece_with_line(at.map_or(0, |at| at + 1)..last);
        let pieces: Vec<usize> = at.into_iter().chain(after).collect();
        // The piece itself first, so that it is drawn, and then the place in it.
        if let Some(at) = at.filter(|at| tries < TRIES && !self.was_drawn(*at)) {
            self.sync.revealing = Some((line, tries + 1));
            self.list.scroll_to(ListOffset {
                item_ix: at,
                offset_in_item: px(0.0),
            });
            cx.notify();
            return;
        }
        let Some(offset) = self
            .parts(&pieces)
            .and_then(|parts| offset_of(&parts, line))
        else {
            // Not measured yet, or a document without lines.
            self.sync.revealing = (tries < TRIES).then_some((line, tries + 1));
            cx.notify();
            return;
        };
        self.sync.revealing = None;
        self.scroll_to_offset(offset.max(1.0), cx);
        self.arrived();
    }

    /// The line to show is at the top. The text goes there too when a link led to it.
    fn arrived(&mut self) {
        if std::mem::take(&mut self.sync.followed) {
            self.sync.scrolled.set(true);
        }
    }

    /// After a frame: goes on to the line to show, and tells where the user scrolled to.
    pub(super) fn drawn(&mut self, cx: &mut Context<Self>) {
        self.go_to_revealed(cx);
        if self.sync.scrolled.take()
            && let Some(line) = self.top_line()
        {
            self.sync.line = Some(line);
            self.sync.unseen = Some(line);
            cx.emit(PreviewEvent::Scrolled(line));
        }
    }

    /// The line that is at the top.
    pub fn line(&self) -> Option<f64> {
        self.sync.line
    }

    /// The line was of another file.
    pub(super) fn forget_line(&mut self) {
        self.sync.line = None;
        self.sync.unseen = None;
        self.sync.revealing = None;
    }

    /// `getPreviousStaticEditorLineByUri`: where the user scrolled to, for the text that shows
    /// next. Only once.
    pub fn take_scrolled_line(&mut self) -> Option<f64> {
        self.sync.unseen.take()
    }

    /// Whether [`Self::drawn`] has something to do.
    pub(super) fn wants_drawn(&self) -> bool {
        self.sync.revealing.is_some() || self.sync.scrolled.get()
    }

    /// The user scrolls: the text follows.
    pub(super) fn user_scrolls(&mut self) {
        self.sync.revealing = None;
        self.sync.scrolled.set(true);
    }

    /// `onDidChangeTextEditorSelection`: the line the cursor is on, from 0.
    pub fn select_line(&mut self, line: Option<usize>, cx: &mut Context<Self>) {
        if self.sync.selected != line {
            self.sync.selected = line;
            let before = self.sync.active;
            self.mark_selected();
            if self.sync.active != before {
                cx.notify();
            }
        }
    }

    /// Finds the part that the cursor is in.
    fn mark_selected(&mut self) {
        let mut lines = Vec::new();
        let mut places = Vec::new();
        if let Some(selected) = self
            .sync
            .selected
            .filter(|_| self.options.mark_editor_selection)
        {
            for (index, piece) in self.pieces.iter().enumerate() {
                let mut part = 0;
                let mut act = |line| {
                    lines.push(line);
                    places.push((index, part));
                    part += 1;
                };
                match *piece {
                    Piece::Block(block) => {
                        part_lines(std::slice::from_ref(&self.blocks[block]), &mut act);
                    }
                    Piece::Item(block, item) => {
                        if let BlockKind::List(list) = &self.blocks[block].kind {
                            let item = &list.items[item];
                            item.line.into_iter().for_each(&mut act);
                            part_lines(&item.blocks, &mut act);
                        }
                    }
                    Piece::End => {}
                }
            }
            let (before, _) = Lines::new(lines).around(selected as f64);
            self.sync.active = before.map(|at| places[at]);
        } else {
            self.sync.active = None;
        }
    }

    /// `dblclick`: the line that was clicked on, unless it was a link.
    pub(super) fn double_clicked(&mut self, y: Pixels, cx: &mut Context<Self>) {
        if !self.options.double_click_to_switch_to_editor || self.hovered_link.is_some() {
            return;
        }
        let y = y - self.list.viewport_bounds().top();
        if let Some(line) = self.line_at_offset(self.scroll_top() + y.as_f32()) {
            cx.emit(PreviewEvent::DoubleClicked(line.max(0.0) as usize));
        }
    }
}

impl Painter<'_, '_> {
    /// Notes where the piece starts. It goes in the piece before anything else.
    pub(super) fn piece_mark(&self) -> AnyElement {
        let drawn = self.view.sync.drawn.clone();
        let (piece, width) = (self.piece, self.view.page.get().width.as_f32());
        canvas(
            move |bounds, _, _| {
                let parts = Parts {
                    page_width: width,
                    top: bounds.top().as_f32(),
                    parts: Vec::new(),
                };
                drawn.borrow_mut().insert(piece, parts);
            },
            |_, _, _, _| {},
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .into_any_element()
    }

    /// Goes in the element of a part, before what is in it: notes where it is, and draws the bar
    /// at its left while the mouse is on it or the cursor in its text.
    pub(super) fn part(
        &mut self,
        element: gpui::Div,
        line: Option<usize>,
        lines_of_code: Option<usize>,
        bar: Option<f32>,
    ) -> gpui::Div {
        let Some(line) = line else {
            return element;
        };
        let part = self.parts;
        self.parts += 1;
        let drawn = self.view.sync.drawn.clone();
        let piece = self.piece;
        let mark = canvas(
            move |bounds, _, _| {
                if let Some(parts) = drawn.borrow_mut().get_mut(&piece) {
                    let top = bounds.top().as_f32() - parts.top;
                    parts.parts.push(Drawn {
                        line,
                        end_line: lines_of_code.map(|lines| line + lines),
                        top,
                        height: bounds.size.height.as_f32(),
                        padding: lines_of_code.map_or(0.0, |_| code::PADDING),
                    });
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full();
        let element = element.relative().child(mark);
        let Some(left) = bar.filter(|_| self.view.options.mark_editor_selection) else {
            return element;
        };
        let group: SharedString = format!("part-{piece}-{part}").into();
        let active = self.view.sync.active == Some((piece, part));
        let (color, hover) = (
            self.colors.markdown_active_block,
            self.colors.markdown_hover_block,
        );
        let bar = div()
            .absolute()
            .top_0()
            .left(px(left))
            .w(px(BAR_WIDTH))
            .h_full()
            .when(active, |bar| {
                bar.bg(rgba(color))
                    .debug_selector(move || format!("markdown-active-{line}"))
            })
            .when(!active, |bar| bar.invisible())
            .group_hover(group.clone(), move |bar| bar.visible().bg(rgba(hover)));
        element.group(group).child(bar)
    }
}
