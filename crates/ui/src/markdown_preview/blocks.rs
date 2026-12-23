//! The blocks of the preview, laid out as `media/markdown.css` and a browser do.

use std::rc::Rc;

use gpui::{AnyElement, Context, FontWeight, SharedString, Window, div, prelude::*, px, rgba, svg};
use markdown::{Align, Block, BlockKind, Cell, Inline, Item, Table};

use super::text::{Face, element_id};
use super::{Column, Fonts, MarkdownPreview, Piece, SCROLLBAR_WIDTH, SIDE_PADDING, TextId};
use crate::active_theme;
use crate::colors::Colors;
use crate::icons;

/// A browser's `padding-left` of `ul` and `ol`, where the bullets and numbers are.
const LIST_INDENT: f32 = 40.0;
/// Between a bullet or number and the text.
const MARKER_GAP: f32 = 8.0;
/// `code { line-height: 1.357em }`
const CODE_LINE_HEIGHT: f32 = 1.357;
/// `pre { padding: 16px }`
pub(super) const CODE_PADDING: f32 = 16.0;
/// `body.scrollBeyondLastLine { margin-bottom: calc(100vh - 22px) }`
const LAST_LINE: f32 = 22.0;

/// Where a block is: how wide it may be, and what it is in.
#[derive(Debug, Clone, Copy)]
pub(super) struct Place {
    pub width: f32,
    pub in_item: bool,
    /// How many lists it is in, bullets and numbers alike.
    pub lists: usize,
    /// In the head of a table: bold.
    pub weight: FontWeight,
}

/// Draws the blocks of one piece.
pub(super) struct Painter<'a, 'b> {
    pub view: &'a MarkdownPreview,
    pub fonts: Rc<Fonts>,
    pub colors: Colors,
    pub piece: usize,
    /// The next text's number, and the next `<details>`' in the document.
    pub texts: usize,
    pub details: usize,
    pub window: &'a mut Window,
    pub cx: &'a mut Context<'b, MarkdownPreview>,
}

/// The space above and below a block, before those of its neighbors run together with it.
fn margins(block: &Block, place: Place, em: f32) -> (f32, f32) {
    match &block.kind {
        BlockKind::Heading(1, _) => (0.0, 16.0),
        BlockKind::Heading(..) => (24.0, 16.0),
        BlockKind::Paragraph(_) if place.in_item => (0.0, 0.7 * em),
        BlockKind::Paragraph(_) | BlockKind::Error { .. } => (0.0, 16.0),
        BlockKind::Text(_) => (0.0, 0.0),
        BlockKind::Code { .. } => (0.0, em),
        BlockKind::Rule => (0.5 * em, 0.5 * em),
        BlockKind::Quote(blocks) => inner_margins(blocks, place, em),
        BlockKind::Details(details) => (
            0.0,
            if details.open {
                inner_margins(&details.blocks, place, em).1
            } else {
                0.0
            },
        ),
        BlockKind::List(list) => {
            let inside = Place {
                in_item: true,
                ..place
            };
            let last = list
                .items
                .last()
                .map_or(0.0, |item| inner_margins(&item.blocks, inside, em).1);
            (0.0, last.max(0.7 * em))
        }
        BlockKind::Table(table) if table.front_matter => (0.0, 16.0),
        BlockKind::Table(_) => (0.0, 0.7 * em),
    }
}

/// The margins of the first and the last of these blocks, which stick out of what they are in.
fn inner_margins(blocks: &[Block], place: Place, em: f32) -> (f32, f32) {
    let first = blocks
        .first()
        .map_or(0.0, |block| margins(block, place, em).0);
    let last = blocks
        .last()
        .map_or(0.0, |block| margins(block, place, em).1);
    (first, last)
}

/// The space between two blocks: the larger of theirs.
fn gap(before: Option<&Block>, block: &Block, place: Place, em: f32) -> f32 {
    let below = before.map_or(0.0, |before| margins(before, place, em).1);
    below.max(margins(block, place, em).0)
}

/// The widths of a table's columns, from the narrowest and the widest each can be: `auto` table
/// layout.
pub(super) fn column_widths(columns: &[Column], width: f32) -> Vec<f32> {
    let min: f32 = columns.iter().map(|(min, _)| min).sum();
    let max: f32 = columns.iter().map(|(_, max)| max).sum();
    if max <= width {
        return columns.iter().map(|(_, max)| *max).collect();
    }
    let spare = (width - min).max(0.0);
    let wanted = (max - min).max(f32::EPSILON);
    columns
        .iter()
        .map(|(min, max)| min + spare * (max - min) / wanted)
        .collect()
}

impl MarkdownPreview {
    pub(super) fn render_piece(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(piece) = self.pieces.get(index).copied() else {
            return div().into_any_element();
        };
        let em = self.options.font_size;
        let place = Place {
            width: (self.page.get().width.as_f32() - SIDE_PADDING * 2.0).max(SCROLLBAR_WIDTH),
            in_item: false,
            lists: 0,
            weight: FontWeight::NORMAL,
        };
        let blocks = self.blocks.clone();
        let mut painter = Painter {
            fonts: self.fonts(window),
            colors: active_theme::colors(cx),
            piece: index,
            texts: 0,
            details: self.details_before[index],
            view: self,
            window,
            cx,
        };
        let above = |block: usize| {
            let before = block.checked_sub(1).map(|before| &blocks[before]);
            gap(before, &blocks[block], place, em)
        };
        let (above, element) = match piece {
            Piece::Block(block) => (above(block), painter.block(&blocks[block], place)),
            Piece::Item(block, item) => {
                let BlockKind::List(list) = &blocks[block].kind else {
                    return div().into_any_element();
                };
                let above = match item.checked_sub(1) {
                    None => above(block),
                    Some(before) => item_gap(&list.items[before], &list.items[item], place, em),
                };
                (
                    above,
                    painter.item(list.start, item, &list.items[item], place),
                )
            }
            Piece::End => {
                let last = blocks
                    .last()
                    .map_or(0.0, |block| margins(block, place, em).1);
                let height = painter.view.page.get().height;
                let space = if painter.view.scroll_beyond_last_line {
                    (height.as_f32() - LAST_LINE).max(0.0)
                } else {
                    0.0
                };
                (0.0, div().h(px(last.max(space))).into_any_element())
            }
        };
        // `body { padding-top: 1em }`
        let top = if index == 0 { em } else { 0.0 };
        div()
            .w_full()
            .px(px(SIDE_PADDING))
            .pt(px(top + above))
            .child(element)
            .into_any_element()
    }
}

/// The space between two items of a list.
fn item_gap(before: &Item, item: &Item, place: Place, em: f32) -> f32 {
    let inside = Place {
        in_item: true,
        ..place
    };
    let below = inner_margins(&before.blocks, inside, em).1;
    below.max(inner_margins(&item.blocks, inside, em).0)
}

impl Painter<'_, '_> {
    pub(super) fn next_text(&mut self) -> TextId {
        self.texts += 1;
        (self.piece, self.texts)
    }

    /// The font size of the page.
    fn em(&self) -> f32 {
        self.view.options.font_size
    }

    fn face(&self, place: Place) -> Face {
        let size = self.em();
        Face {
            size,
            line_height: size * self.view.options.line_height,
            weight: place.weight,
            color: self.colors.editor_fg,
        }
    }

    fn heading_face(&self, level: u8) -> Face {
        let times = match level {
            1 => 2.0,
            2 => 1.5,
            3 => 1.25,
            4 => 1.0,
            5 => 0.875,
            _ => 0.85,
        };
        let size = self.em() * times;
        Face {
            size,
            line_height: size * 1.25,
            weight: FontWeight::SEMIBOLD,
            color: self.colors.editor_fg,
        }
    }

    /// Blocks under each other, with the space between them.
    pub(super) fn blocks(&mut self, blocks: &[Block], place: Place) -> gpui::Div {
        let em = self.em();
        let mut column = div().w_full().flex().flex_col();
        for (index, block) in blocks.iter().enumerate() {
            // The space above the first one is outside of what it is in.
            let above = match index.checked_sub(1) {
                Some(before) => gap(Some(&blocks[before]), block, place, em),
                None => 0.0,
            };
            let element = self.block(block, place);
            column = column.child(div().w_full().pt(px(above)).child(element));
        }
        column
    }

    pub(super) fn block(&mut self, block: &Block, place: Place) -> AnyElement {
        let element = match &block.kind {
            BlockKind::Heading(level, inlines) => {
                let face = self.heading_face(*level);
                let color = self.colors.markdown_line;
                div()
                    .w_full()
                    .debug_selector({
                        let level = *level;
                        move || format!("markdown-h{level}")
                    })
                    .when(*level <= 2, |heading| {
                        heading
                            .pb(px(face.size * 0.3))
                            .border_b_1()
                            .border_color(rgba(color))
                    })
                    .child(self.text(inlines, face, block.align))
            }
            BlockKind::Paragraph(inlines) | BlockKind::Text(inlines) => {
                let face = self.face(place);
                div().w_full().child(self.text(inlines, face, block.align))
            }
            BlockKind::Rule => div()
                .w_full()
                .debug_selector(|| "markdown-rule".into())
                .h(px(2.0))
                .border_b_1()
                .border_color(rgba(self.colors.markdown_line)),
            BlockKind::Code { language, text } => self.code(language.as_deref(), text, place),
            BlockKind::Quote(blocks) => {
                let inside = Place {
                    width: place.width - 5.0 - 10.0 - 16.0,
                    ..place
                };
                div()
                    .w_full()
                    .debug_selector(|| "markdown-quote".into())
                    .pl(px(10.0))
                    .pr(px(16.0))
                    .border_l(px(5.0))
                    .rounded(px(2.0))
                    .border_color(rgba(self.colors.text_quote_border))
                    .bg(rgba(self.colors.text_quote_bg))
                    .child(self.blocks(blocks, inside))
            }
            BlockKind::List(list) => {
                let em = self.em();
                let mut column = div().w_full().flex().flex_col();
                for (index, item) in list.items.iter().enumerate() {
                    let above = match index.checked_sub(1) {
                        Some(before) => item_gap(&list.items[before], item, place, em),
                        None => 0.0,
                    };
                    let element = self.item(list.start, index, item, place);
                    column = column.child(div().w_full().pt(px(above)).child(element));
                }
                column
            }
            BlockKind::Table(table) => self.table(table, block.align, place),
            BlockKind::Details(details) => {
                let ordinal = self.details;
                self.details += 1;
                let id = self.next_text();
                let icon = if details.open {
                    icons::CHEVRON_DOWN
                } else {
                    icons::CHEVRON_RIGHT
                };
                let em = self.em();
                let color = self.colors.editor_fg;
                let line_height = self.face(place).line_height;
                let summary = div()
                    .id(element_id("summary", id))
                    .debug_selector(move || format!("markdown-summary-{ordinal}"))
                    .w_full()
                    .flex()
                    .flex_row()
                    .on_click(self.cx.listener(move |preview, _, _, cx| {
                        preview.toggle_details(ordinal, cx);
                    }))
                    .child(
                        div()
                            .flex_none()
                            .w(px(em + 2.0))
                            .h(px(line_height))
                            .flex()
                            .items_center()
                            .child(
                                svg()
                                    .data(icon.as_bytes())
                                    .size(px(em))
                                    .text_color(rgba(color)),
                            ),
                    );
                let inside = Place {
                    width: place.width - em - 2.0,
                    ..place
                };
                let summary = summary.child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(self.blocks(&details.summary, inside)),
                );
                let content = if details.open {
                    let above = inner_margins(&details.blocks, place, em).0;
                    let blocks = self.blocks(&details.blocks, place);
                    Some(div().w_full().pt(px(above)).child(blocks))
                } else {
                    // Their numbers are taken all the same.
                    self.details += super::count_details(&details.blocks);
                    None
                };
                div().w_full().child(summary).children(content)
            }
            BlockKind::Error { title, detail } => {
                let color = self.colors.editor_error_fg;
                let face = Face {
                    color,
                    ..self.face(place)
                };
                let line_height = px(face.line_height);
                div()
                    .w_full()
                    .debug_selector(|| "markdown-error".into())
                    .px(px(13.0))
                    .py(px(8.0))
                    .border_l(px(4.0))
                    .border_color(rgba(color))
                    .bg(rgba(self.colors.input_error_bg))
                    .text_color(rgba(color))
                    .text_size(px(face.size))
                    .line_height(line_height)
                    .child(
                        div()
                            .font(self.fonts.body.clone())
                            .font_weight(FontWeight::BOLD)
                            .child(title.clone()),
                    )
                    .child(
                        div()
                            .pt(px(6.0))
                            .font(self.fonts.code.clone())
                            .child(detail.clone()),
                    )
            }
        };
        element.into_any_element()
    }

    /// An item of a list: its bullet or number at the left of its blocks.
    pub(super) fn item(
        &mut self,
        start: Option<u64>,
        index: usize,
        item: &Item,
        place: Place,
    ) -> AnyElement {
        let marker = match (start, place.lists) {
            (Some(first), _) => format!("{}.", first.saturating_add(index as u64)),
            (None, 0) => "•".to_owned(),
            (None, 1) => "◦".to_owned(),
            (None, _) => "▪".to_owned(),
        };
        let face = self.face(place);
        let inside = Place {
            width: place.width - LIST_INDENT,
            in_item: true,
            lists: place.lists + 1,
            ..place
        };
        let name = marker.clone();
        div()
            .w_full()
            .flex()
            .flex_row()
            .child(
                div()
                    .debug_selector(move || format!("markdown-marker-{name}"))
                    .flex_none()
                    .w(px(LIST_INDENT))
                    .pr(px(MARKER_GAP))
                    .flex()
                    .justify_end()
                    .whitespace_nowrap()
                    .font(self.fonts.body.clone())
                    .text_size(px(face.size))
                    .line_height(px(face.line_height))
                    .child(marker),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(self.blocks(&item.blocks, inside)),
            )
            .into_any_element()
    }

    /// The narrowest and the widest these blocks can be.
    fn widths(&self, blocks: &[Block], place: Place) -> (f32, f32) {
        let mut widest = (1.0_f32, 1.0_f32);
        for block in blocks {
            let (min, max) = match &block.kind {
                BlockKind::Heading(level, inlines) => {
                    self.text_widths(inlines, self.heading_face(*level))
                }
                BlockKind::Paragraph(inlines) | BlockKind::Text(inlines) => {
                    self.text_widths(inlines, self.face(place))
                }
                BlockKind::Code { text, .. } => {
                    let style = markdown::Style {
                        code: true,
                        ..markdown::Style::default()
                    };
                    let longest = text.lines().max_by_key(|line| line.len()).unwrap_or("");
                    let line = [Inline::Text(longest.to_owned(), style)];
                    let (_, max) = self.text_widths(&line, self.face(place));
                    (100.0, max + CODE_PADDING * 2.0 + 2.0)
                }
                BlockKind::Quote(blocks) => {
                    let (min, max) = self.widths(blocks, place);
                    (min + 31.0, max + 31.0)
                }
                BlockKind::List(list) => {
                    list.items.iter().fold((0.0_f32, 0.0_f32), |widest, item| {
                        let (min, max) = self.widths(&item.blocks, place);
                        (
                            widest.0.max(min + LIST_INDENT),
                            widest.1.max(max + LIST_INDENT),
                        )
                    })
                }
                BlockKind::Table(table) => {
                    let columns = self.columns(table, place);
                    (
                        columns.iter().map(|(min, _)| min).sum(),
                        columns.iter().map(|(_, max)| max).sum(),
                    )
                }
                BlockKind::Details(details) => {
                    let summary = self.widths(&details.summary, place);
                    let content = self.widths(&details.blocks, place);
                    let arrow = self.em() + 2.0;
                    (
                        content.0.max(summary.0 + arrow),
                        content.1.max(summary.1 + arrow),
                    )
                }
                BlockKind::Rule | BlockKind::Error { .. } => (0.0, 0.0),
            };
            widest = (widest.0.max(min), widest.1.max(max));
        }
        widest
    }

    /// The narrowest and the widest each column of a table can be, with the space in its cells.
    fn columns(&self, table: &Table, place: Place) -> Rc<Vec<Column>> {
        let key = std::ptr::from_ref(table) as usize;
        if let Some(columns) = self.view.columns.borrow().get(&key) {
            return columns.clone();
        }
        let side = cell_padding(table).0 * 2.0 + if table.front_matter { 1.0 } else { 0.0 };
        let mut columns: Vec<Column> = Vec::new();
        // Cells over several columns only widen the last of them.
        for wide in [false, true] {
            for row in &table.rows {
                let mut at = 0;
                for cell in &row.cells {
                    let end = at + usize::from(cell.columns);
                    if columns.len() < end {
                        columns.resize(end, (0.0, 0.0));
                    }
                    if (cell.columns > 1) == wide {
                        let (min, max) = self.widths(&cell.blocks, cell_place(cell, place));
                        let others = columns[at..end - 1].iter().fold((0.0, 0.0), |sum, column| {
                            (sum.0 + column.0, sum.1 + column.1)
                        });
                        let last = &mut columns[end - 1];
                        last.0 = last.0.max(min + side - others.0);
                        last.1 = last.1.max(max + side - others.1).max(last.0);
                    }
                    at = end;
                }
            }
        }
        let columns = Rc::new(columns);
        self.view.columns.borrow_mut().insert(key, columns.clone());
        columns
    }

    fn table(&mut self, table: &Table, align: Align, place: Place) -> gpui::Div {
        let columns = column_widths(&self.columns(table, place), place.width);
        let (side, top) = cell_padding(table);
        let colors = self.colors;
        let mut body_rows = 0;
        let mut rows = Vec::new();
        for (number, row) in table.rows.iter().enumerate() {
            let mut line = div().flex().flex_row();
            let mut at = 0;
            for cell in &row.cells {
                let end = (at + usize::from(cell.columns)).min(columns.len());
                let width: f32 = columns[at..end].iter().sum();
                let first_column = at == 0;
                at = end;
                let mut inside = cell_place(cell, place);
                inside.width = width - side * 2.0;
                let content = self.blocks(&cell.blocks, inside);
                line = line.child(
                    div()
                        .flex_none()
                        .w(px(width))
                        .px(px(side))
                        .py(px(top))
                        // `td { vertical-align: inherit }`, which is `middle` in a row.
                        .when(!table.front_matter, |cell| {
                            cell.flex().flex_col().justify_center()
                        })
                        .map(|element| {
                            if table.front_matter {
                                element
                                    .border_color(rgba(colors.widget_border_outer))
                                    .border_r_1()
                                    .border_b_1()
                                    .when(first_column, |cell| cell.border_l_1())
                                    .when(number == 0, |cell| cell.border_t_1())
                            } else if cell.header {
                                element
                                    .border_color(rgba(colors.markdown_line_strong))
                                    .border_b_1()
                            } else {
                                element
                                    .border_color(rgba(colors.markdown_line))
                                    .when(!row.head && body_rows > 0, |cell| cell.border_t_1())
                            }
                        })
                        .child(content),
                );
            }
            if !row.head {
                body_rows += 1;
            }
            rows.push(line);
        }
        let id = self.next_text();
        let table = div()
            .id(element_id("table", id))
            .debug_selector(|| "markdown-table".into())
            .max_w_full()
            .overflow_x_scroll()
            .restrict_scroll_to_axis()
            .flex()
            .flex_col()
            .children(rows);
        let row = div().w_full().flex().flex_row();
        match align {
            Align::Left => row,
            Align::Center => row.justify_center(),
            Align::Right => row.justify_end(),
        }
        .child(table)
    }

    /// A code block.
    fn code(&mut self, _language: Option<&str>, text: &str, _place: Place) -> gpui::Div {
        let id = self.next_text();
        let size = self.em();
        // `tab-size: 4`
        let text: SharedString = expand_tabs(text).into();
        div()
            .w_full()
            .debug_selector(|| "markdown-code".into())
            .rounded(px(3.0))
            .border_1()
            .border_color(rgba(self.colors.widget_border_outer))
            .bg(rgba(self.colors.text_code_bg))
            .child(
                div()
                    .id(element_id("code", id))
                    .w_full()
                    .p(px(CODE_PADDING))
                    .overflow_x_scroll()
                    .restrict_scroll_to_axis()
                    .font(self.fonts.code.clone())
                    .text_size(px(size))
                    .line_height(px(size * CODE_LINE_HEIGHT))
                    .when(!self.view.wrap_code, |code| code.whitespace_nowrap())
                    .child(text),
            )
    }

    /// An image: its text, until images are here.
    pub(super) fn image(&mut self, image: &markdown::Image, _face: Face) -> AnyElement {
        div()
            .font(self.fonts.body.clone())
            .child(image.alt.clone())
            .into_any_element()
    }

    pub(super) fn image_width(&self, _image: &markdown::Image) -> f32 {
        0.0
    }
}

/// The space in a cell, at its sides and above and below its text.
fn cell_padding(table: &Table) -> (f32, f32) {
    if table.front_matter {
        (13.0, 6.0)
    } else {
        (10.0, 5.0)
    }
}

/// `th` is bold.
fn cell_place(cell: &Cell, place: Place) -> Place {
    Place {
        in_item: false,
        weight: if cell.header {
            FontWeight::BOLD
        } else {
            place.weight
        },
        ..place
    }
}

/// Spaces for the tabs, up to the next fourth column.
pub(super) fn expand_tabs(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut column = 0;
    for c in text.chars() {
        match c {
            '\t' => {
                let spaces = 4 - column % 4;
                out.extend(std::iter::repeat_n(' ', spaces));
                column += spaces;
            }
            '\n' => {
                out.push(c);
                column = 0;
            }
            _ => {
                out.push(c);
                column += 1;
            }
        }
    }
    out
}
