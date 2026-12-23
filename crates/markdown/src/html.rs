//! The HTML of a preview as the blocks it draws: what Markdown makes, and the tags that README
//! files use besides it (`div`, `p` and `center` with `align`, `img` with a size, `picture`,
//! `details`, `kbd`, `sub`, `sup` and the like). Another tag shows what is in it; a script, a
//! style and an embedded page do not show, as VS Code's preview runs none.

use std::sync::Arc;

use html5ever::tendril::TendrilSink;
use html5ever::tree_builder::TreeBuilderOpts;
use html5ever::{ParseOpts, parse_document};
use markup5ever_rcdom::{Handle, NodeData, RcDom};

/// How deep the elements that are read may be in each other. The text of deeper ones still shows.
const MAX_DEPTH: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Block {
    /// The line of the document it starts on, from 0.
    pub line: Option<usize>,
    /// The ids links go to: its own, and those of what is in its text.
    pub ids: Vec<String>,
    pub align: Align,
    pub kind: BlockKind,
}

#[derive(Debug, Clone, PartialEq)]
pub enum BlockKind {
    Heading(u8, Vec<Inline>),
    Paragraph(Vec<Inline>),
    /// Text that is in no paragraph, such as a list item's: without space around it.
    Text(Vec<Inline>),
    Code {
        language: Option<String>,
        text: String,
    },
    Quote(Vec<Block>),
    List(List),
    Table(Table),
    Rule,
    Details(Details),
    /// Front matter that cannot be read.
    Error {
        title: String,
        detail: String,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct List {
    /// The number of the first item; `None` for bullets.
    pub start: Option<u64>,
    pub items: Vec<Item>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub line: Option<usize>,
    pub blocks: Vec<Block>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Table {
    /// The table of a file's front matter, which has borders all around.
    pub front_matter: bool,
    pub rows: Vec<Row>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub line: Option<usize>,
    /// In the table's head, which has a line under it.
    pub head: bool,
    pub cells: Vec<Cell>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Cell {
    /// A `th`: its text is bold.
    pub header: bool,
    pub columns: u16,
    pub blocks: Vec<Block>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Details {
    pub open: bool,
    pub summary: Vec<Block>,
    pub blocks: Vec<Block>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Inline {
    Text(String, Style),
    Image(Image),
    Break,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Style {
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    pub code: bool,
    pub keyboard: bool,
    pub sub: bool,
    pub sup: bool,
    pub link: Option<Arc<Link>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    pub href: String,
    pub title: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Length {
    Pixels(f32),
    /// Of the width there is, from 0 to 1.
    Part(f32),
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Image {
    pub src: String,
    /// `<picture>`: what shows instead in a dark theme and in a light one.
    pub dark: Option<String>,
    pub light: Option<String>,
    pub alt: String,
    pub title: Option<String>,
    pub width: Option<Length>,
    pub height: Option<Length>,
    pub link: Option<Arc<Link>>,
}

/// The line of the block that a link to `#id` goes to: that of its heading, or of the text that
/// the anchor is in.
pub fn line_of_id(blocks: &[Block], id: &str) -> Option<usize> {
    blocks.iter().find_map(|block| {
        let inside = match &block.kind {
            BlockKind::Quote(blocks) => line_of_id(blocks, id),
            BlockKind::List(list) => list.items.iter().find_map(|item| {
                line_of_id(&item.blocks, id).map(|line| line.max(item.line.unwrap_or(line)))
            }),
            BlockKind::Table(table) => table
                .rows
                .iter()
                .flat_map(|row| &row.cells)
                .find_map(|cell| line_of_id(&cell.blocks, id)),
            BlockKind::Details(details) => {
                line_of_id(&details.summary, id).or_else(|| line_of_id(&details.blocks, id))
            }
            _ => None,
        };
        let here = block.ids.iter().any(|other| other == id);
        inside.or_else(|| here.then_some(block.line).flatten())
    })
}

/// Reads the HTML of a preview.
pub fn read(html: &str) -> Vec<Block> {
    let options = ParseOpts {
        tree_builder: TreeBuilderOpts {
            // A page without a doctype is not in quirks mode, where a table does not end the
            // paragraph before it. VS Code's page has a doctype.
            iframe_srcdoc: true,
            ..TreeBuilderOpts::default()
        },
        ..ParseOpts::default()
    };
    let dom = parse_document(RcDom::default(), options).one(html);
    let mut flow = Flow::default();
    flow.children(&dom.document, &Context::default());
    flow.finish()
}

fn attribute(node: &Handle, name: &str) -> Option<String> {
    let NodeData::Element { attrs, .. } = &node.data else {
        return None;
    };
    attrs
        .borrow()
        .iter()
        .find(|attribute| &*attribute.name.local == name)
        .map(|attribute| attribute.value.to_string())
}

fn tag(node: &Handle) -> Option<&str> {
    match &node.data {
        NodeData::Element { name, .. } => Some(&name.local),
        _ => None,
    }
}

fn line(node: &Handle) -> Option<usize> {
    attribute(node, "data-line")?.parse().ok()
}

fn has_class(node: &Handle, class: &str) -> bool {
    attribute(node, "class").is_some_and(|classes| classes.split_whitespace().any(|c| c == class))
}

/// The text in an element, however deep, as it is written.
fn text_of(node: &Handle) -> String {
    let mut text = String::new();
    let mut stack = vec![node.clone()];
    while let Some(node) = stack.pop() {
        if let NodeData::Text { contents } = &node.data {
            text.push_str(&contents.borrow());
        }
        if tag(&node) == Some("br") {
            text.push('\n');
        }
        if !matches!(tag(&node), Some("script" | "style")) {
            stack.extend(node.children.borrow().iter().rev().cloned());
        }
    }
    text
}

fn length(value: &str) -> Option<Length> {
    let value = value.trim();
    let (number, part) = match value.strip_suffix('%') {
        Some(number) => (number, true),
        None => (value.strip_suffix("px").unwrap_or(value), false),
    };
    let number: f32 = number.trim().parse().ok()?;
    if !number.is_finite() || number <= 0.0 {
        return None;
    }
    Some(if part {
        Length::Part(number / 100.0)
    } else {
        Length::Pixels(number)
    })
}

/// The `align` attribute, or `text-align` in `style`.
fn align(node: &Handle) -> Option<Align> {
    let style = attribute(node, "style").and_then(|style| {
        style.split(';').find_map(|rule| {
            let (name, value) = rule.split_once(':')?;
            name.trim()
                .eq_ignore_ascii_case("text-align")
                .then(|| value.trim().to_owned())
        })
    });
    let value = style.or_else(|| attribute(node, "align"))?;
    match value.to_ascii_lowercase().as_str() {
        "left" => Some(Align::Left),
        "center" | "middle" => Some(Align::Center),
        "right" => Some(Align::Right),
        _ => None,
    }
}

/// What the elements around a piece of the document make of it.
#[derive(Debug, Clone, Default)]
struct Context {
    align: Align,
    style: Style,
    depth: usize,
}

/// The blocks of an element, and the text after the last of them that is in no block yet.
#[derive(Debug, Default)]
struct Flow {
    blocks: Vec<Block>,
    inlines: Vec<Inline>,
    ids: Vec<String>,
    /// The line of a piece of raw HTML, for the block that comes next.
    marker: Option<usize>,
}

impl Flow {
    fn children(&mut self, node: &Handle, context: &Context) {
        for child in node.children.borrow().iter() {
            self.node(child, context);
        }
    }

    /// The blocks in an element, read on their own.
    fn inside(node: &Handle, context: &Context) -> Vec<Block> {
        let mut flow = Flow::default();
        flow.children(node, context);
        flow.finish()
    }

    /// The text in an element, its ids and its side. Blocks in it are lines of the text.
    fn text_inside(node: &Handle, context: &Context) -> (Vec<Inline>, Vec<String>, Align) {
        let mut flow = Flow::default();
        flow.children(node, context);
        if flow.blocks.is_empty() {
            let ids = std::mem::take(&mut flow.ids);
            return (collapse(flow.inlines), ids, context.align);
        }
        let blocks = flow.finish();
        let align = blocks.first().map_or(context.align, |block| block.align);
        let (mut inlines, mut ids) = (Vec::new(), Vec::new());
        lines_of(blocks, &mut inlines, &mut ids);
        (inlines, ids, align)
    }

    fn finish(mut self) -> Vec<Block> {
        self.flush(Align::Left);
        // Ids after the last text go to the block before them.
        if let Some(last) = self.blocks.last_mut() {
            last.ids.append(&mut self.ids);
        }
        self.blocks
    }

    /// The text so far becomes a block.
    fn flush(&mut self, align: Align) {
        let inlines = collapse(std::mem::take(&mut self.inlines));
        if !inlines.is_empty() {
            self.push(None, align, BlockKind::Text(inlines));
        }
    }

    fn push(&mut self, line: Option<usize>, align: Align, kind: BlockKind) {
        let marker = self.marker.take();
        self.blocks.push(Block {
            line: line.or(marker),
            ids: std::mem::take(&mut self.ids),
            align,
            kind,
        });
    }

    fn node(&mut self, node: &Handle, context: &Context) {
        match &node.data {
            NodeData::Text { contents } => {
                self.inlines.push(Inline::Text(
                    contents.borrow().to_string(),
                    context.style.clone(),
                ));
            }
            NodeData::Element { .. } if context.depth >= MAX_DEPTH => {
                self.inlines
                    .push(Inline::Text(text_of(node), context.style.clone()));
            }
            NodeData::Element { .. } => self.element(node, context),
            _ => {}
        }
    }

    fn element(&mut self, node: &Handle, outer: &Context) {
        let Some(name) = tag(node) else {
            return;
        };
        let mut context = outer.clone();
        context.depth += 1;
        let style = &mut context.style;
        match name {
            "b" | "strong" => style.bold = true,
            "i" | "em" | "cite" | "dfn" | "var" => style.italic = true,
            "u" | "ins" => style.underline = true,
            "s" | "del" | "strike" => style.strike = true,
            "code" | "tt" | "samp" => style.code = true,
            "kbd" => style.keyboard = true,
            "sub" => style.sub = true,
            "sup" => style.sup = true,
            "a" => {
                if let Some(href) = attribute(node, "href") {
                    style.link = Some(Arc::new(Link {
                        href,
                        title: attribute(node, "title"),
                    }));
                }
            }
            _ => {}
        }
        // `<a name>`: an old way to give a place an id.
        let ids = [
            attribute(node, "id"),
            (name == "a").then(|| attribute(node, "name")).flatten(),
        ];
        let ids: Vec<String> = ids
            .into_iter()
            .flatten()
            .filter(|id| !id.is_empty())
            .collect();
        match name {
            "br" => self.inlines.push(Inline::Break),
            "img" => {
                self.ids.extend(ids);
                self.image(node, None, None, &context);
            }
            "picture" => self.picture(node, &context),
            "script" | "style" | "head" | "title" | "template" | "iframe" | "object" | "embed"
            | "noscript" | "svg" | "math" | "video" | "audio" | "canvas" | "input" | "select"
            | "textarea" | "button" | "source" => {}
            "p" | "div" | "center" | "section" | "article" | "header" | "footer" | "main"
            | "nav" | "aside" | "figure" | "figcaption" | "address" | "h1" | "h2" | "h3" | "h4"
            | "h5" | "h6" | "blockquote" | "ul" | "ol" | "dl" | "li" | "dt" | "dd" | "table"
            | "pre" | "hr" | "details" | "summary" | "form" | "fieldset" => {
                self.flush(outer.align);
                self.ids.extend(ids);
                if let Some(align) = align(node) {
                    context.align = align;
                }
                self.block(name, node, context);
            }
            _ => {
                self.ids.extend(ids);
                self.children(node, &context);
            }
        }
    }

    fn block(&mut self, name: &str, node: &Handle, mut context: Context) {
        let line = line(node);
        let align = context.align;
        match name {
            "p" => {
                let (inlines, ids, align) = Self::text_inside(node, &context);
                self.ids.extend(ids);
                if !inlines.is_empty() {
                    self.push(line, align, BlockKind::Paragraph(inlines));
                }
            }
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                let level = name.as_bytes()[1] - b'0';
                let (inlines, ids, align) = Self::text_inside(node, &context);
                self.ids.extend(ids);
                self.push(line, align, BlockKind::Heading(level, inlines));
            }
            "hr" => self.push(line, align, BlockKind::Rule),
            "blockquote" => {
                let blocks = Self::inside(node, &context);
                self.push(line, align, BlockKind::Quote(blocks));
            }
            "pre" => {
                let code = node
                    .children
                    .borrow()
                    .iter()
                    .find(|child| tag(child) == Some("code"))
                    .cloned();
                let language = code
                    .as_ref()
                    .and_then(|code| attribute(code, "class"))
                    .and_then(|classes| {
                        classes
                            .split_whitespace()
                            .find_map(|class| class.strip_prefix("language-"))
                            .map(str::to_owned)
                    });
                let line = line.or_else(|| code.as_ref().and_then(self::line));
                let text = text_of(node);
                let text = text.strip_suffix('\n').unwrap_or(&text).to_owned();
                self.push(line, align, BlockKind::Code { language, text });
            }
            "ul" | "ol" => {
                let start = (name == "ol").then(|| {
                    attribute(node, "start")
                        .and_then(|start| start.parse().ok())
                        .unwrap_or(1)
                });
                let items = node
                    .children
                    .borrow()
                    .iter()
                    .filter(|child| tag(child).is_some())
                    .map(|child| Item {
                        line: self::line(child),
                        blocks: if tag(child) == Some("li") {
                            Self::inside(child, &context)
                        } else {
                            let mut flow = Flow::default();
                            flow.node(child, &context);
                            flow.finish()
                        },
                    })
                    .collect();
                self.push(line, align, BlockKind::List(List { start, items }));
            }
            "table" => {
                let front_matter = has_class(node, "frontmatter");
                let mut rows = Vec::new();
                table_rows(node, false, &context, &mut rows);
                if !rows.is_empty() {
                    let table = Table { front_matter, rows };
                    self.push(line, align, BlockKind::Table(table));
                }
            }
            "details" => {
                let summary = node
                    .children
                    .borrow()
                    .iter()
                    .find(|child| tag(child) == Some("summary"))
                    .cloned();
                let mut flow = Flow::default();
                for child in node.children.borrow().iter() {
                    if tag(child) != Some("summary") {
                        flow.node(child, &context);
                    }
                }
                let details = Details {
                    open: attribute(node, "open").is_some(),
                    summary: match summary {
                        Some(summary) => Self::inside(&summary, &context),
                        // What browsers write themselves.
                        None => vec![Block {
                            line: None,
                            ids: Vec::new(),
                            align: Align::Left,
                            kind: BlockKind::Text(vec![Inline::Text(
                                "Details".into(),
                                Style::default(),
                            )]),
                        }],
                    },
                    blocks: flow.finish(),
                };
                self.push(line, align, BlockKind::Details(details));
            }
            "div" if has_class(node, "frontmatter-error") => {
                let mut texts = node
                    .children
                    .borrow()
                    .iter()
                    .map(text_of)
                    .collect::<Vec<_>>()
                    .into_iter();
                let title = texts.next().unwrap_or_default();
                let detail = texts.collect::<String>();
                self.push(None, align, BlockKind::Error { title, detail });
            }
            _ => {
                if name == "center" {
                    context.align = Align::Center;
                }
                // The empty element before raw HTML says its line. A `div` the raw HTML closes
                // later, or not at all, has the Markdown after it in it.
                if line.is_some() {
                    self.marker = line;
                }
                let count = self.blocks.len();
                self.children(node, &context);
                self.flush(context.align);
                if name == "dd" {
                    // Set in, as a list's text.
                    let blocks = self.blocks.split_off(count);
                    if !blocks.is_empty() {
                        self.push(None, align, BlockKind::Quote(blocks));
                    }
                }
            }
        }
    }

    fn image(
        &mut self,
        node: &Handle,
        dark: Option<String>,
        light: Option<String>,
        context: &Context,
    ) {
        let Some(src) = attribute(node, "src").filter(|src| !src.trim().is_empty()) else {
            return;
        };
        self.inlines.push(Inline::Image(Image {
            src: src.trim().to_owned(),
            dark,
            light,
            alt: attribute(node, "alt").unwrap_or_default(),
            title: attribute(node, "title"),
            width: attribute(node, "width").as_deref().and_then(length),
            height: attribute(node, "height").as_deref().and_then(length),
            link: context.style.link.clone(),
        }));
    }

    /// `<picture>` as README files use it: an image for dark themes and one for light ones.
    fn picture(&mut self, node: &Handle, context: &Context) {
        let (mut dark, mut light) = (None, None);
        for child in node.children.borrow().iter() {
            match tag(child) {
                Some("source") => {
                    let media = attribute(child, "media").unwrap_or_default();
                    // The first of the images of a `srcset`, without its size.
                    let src = attribute(child, "srcset").and_then(|set| {
                        let first = set.split(',').next()?;
                        first.split_whitespace().next().map(str::to_owned)
                    });
                    if media.contains("prefers-color-scheme") {
                        let slot = if media.contains("dark") {
                            &mut dark
                        } else {
                            &mut light
                        };
                        if slot.is_none() {
                            *slot = src;
                        }
                    }
                }
                Some("img") => self.image(child, dark.take(), light.take(), context),
                _ => {}
            }
        }
    }
}

/// The text of these blocks, each on a line of its own.
fn lines_of(blocks: Vec<Block>, inlines: &mut Vec<Inline>, ids: &mut Vec<String>) {
    for block in blocks {
        ids.extend(block.ids);
        let line = match block.kind {
            BlockKind::Heading(_, line) | BlockKind::Paragraph(line) | BlockKind::Text(line) => {
                line
            }
            BlockKind::Code { text, .. } => vec![Inline::Text(
                text,
                Style {
                    code: true,
                    ..Style::default()
                },
            )],
            BlockKind::Quote(blocks) => {
                lines_of(blocks, inlines, ids);
                continue;
            }
            BlockKind::List(list) => {
                for item in list.items {
                    lines_of(item.blocks, inlines, ids);
                }
                continue;
            }
            BlockKind::Table(table) => {
                for cell in table.rows.into_iter().flat_map(|row| row.cells) {
                    lines_of(cell.blocks, inlines, ids);
                }
                continue;
            }
            BlockKind::Details(details) => {
                lines_of(details.summary, inlines, ids);
                lines_of(details.blocks, inlines, ids);
                continue;
            }
            BlockKind::Rule | BlockKind::Error { .. } => continue,
        };
        if !line.is_empty() {
            if !inlines.is_empty() {
                inlines.push(Inline::Break);
            }
            inlines.extend(line);
        }
    }
}

/// The rows of a table, in its parts and out of them.
fn table_rows(node: &Handle, head: bool, context: &Context, rows: &mut Vec<Row>) {
    for child in node.children.borrow().iter() {
        match tag(child) {
            Some("thead") => table_rows(child, true, context, rows),
            Some("tbody" | "tfoot") => table_rows(child, false, context, rows),
            Some("tr") => {
                let cells = child
                    .children
                    .borrow()
                    .iter()
                    .filter(|cell| matches!(tag(cell), Some("td" | "th")))
                    .map(|cell| {
                        let mut context = context.clone();
                        context.depth += 1;
                        let header = tag(cell) == Some("th");
                        context.style.bold |= header;
                        // `th { text-align: left }` in `markdown.css`.
                        let inherited = if header { Align::Left } else { context.align };
                        context.align = align(cell).or_else(|| align(child)).unwrap_or(inherited);
                        Cell {
                            header,
                            columns: attribute(cell, "colspan")
                                .and_then(|span| span.parse().ok())
                                .map_or(1, |span: u16| span.clamp(1, 100)),
                            blocks: aligned(Flow::inside(cell, &context), context.align),
                        }
                    })
                    .collect();
                rows.push(Row {
                    line: line(child),
                    head,
                    cells,
                });
            }
            _ => {}
        }
    }
}

/// The text of a cell that no block has takes the cell's side.
fn aligned(mut blocks: Vec<Block>, align: Align) -> Vec<Block> {
    for block in &mut blocks {
        if matches!(block.kind, BlockKind::Text(_)) {
            block.align = align;
        }
    }
    blocks
}

/// White space as HTML shows it: one space for any run of it, none at the ends of a line.
fn collapse(inlines: Vec<Inline>) -> Vec<Inline> {
    let mut out: Vec<Inline> = Vec::new();
    // Whether the text so far ends in a space, or is at the start of a line.
    let mut space = true;
    for inline in inlines {
        match inline {
            Inline::Text(text, style) => {
                let mut kept = String::with_capacity(text.len());
                for c in text.chars() {
                    if matches!(c, ' ' | '\n' | '\t' | '\r' | '\u{c}') {
                        if !space {
                            kept.push(' ');
                        }
                        space = true;
                    } else {
                        kept.push(c);
                        space = false;
                    }
                }
                if kept.is_empty() {
                    continue;
                }
                match out.last_mut() {
                    Some(Inline::Text(before, same)) if *same == style => before.push_str(&kept),
                    _ => out.push(Inline::Text(kept, style)),
                }
            }
            Inline::Break => {
                trim_end(&mut out);
                out.push(Inline::Break);
                space = true;
            }
            Inline::Image(image) => {
                out.push(Inline::Image(image));
                space = false;
            }
        }
    }
    trim_end(&mut out);
    // A break at the end makes no line.
    if matches!(out.last(), Some(Inline::Break)) {
        out.pop();
    }
    out
}

fn trim_end(inlines: &mut Vec<Inline>) {
    if let Some(Inline::Text(text, _)) = inlines.last_mut() {
        text.truncate(text.trim_end_matches(' ').len());
        if text.is_empty() {
            inlines.pop();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Options, parse};

    fn blocks(text: &str) -> Vec<Block> {
        parse(text, &Options::default())
    }

    fn plain(text: &str) -> Inline {
        Inline::Text(text.into(), Style::default())
    }

    fn styled(text: &str, set: impl Fn(&mut Style)) -> Inline {
        let mut style = Style::default();
        set(&mut style);
        Inline::Text(text.into(), style)
    }

    fn texts(blocks: &[Block]) -> Vec<&BlockKind> {
        blocks.iter().map(|block| &block.kind).collect()
    }

    #[test]
    fn markdown_makes_blocks_with_lines_and_ids() {
        let blocks = blocks("# Title\n\nSome *text* and\n**more** `code`.\n");
        assert_eq!(blocks[0].line, Some(0));
        assert_eq!(blocks[0].ids, ["title"]);
        assert_eq!(blocks[0].kind, BlockKind::Heading(1, vec![plain("Title")]));
        assert_eq!(blocks[1].line, Some(2));
        assert_eq!(
            blocks[1].kind,
            BlockKind::Paragraph(vec![
                plain("Some "),
                styled("text", |s| s.italic = true),
                plain(" and "),
                styled("more", |s| s.bold = true),
                plain(" "),
                styled("code", |s| s.code = true),
                plain("."),
            ])
        );
    }

    #[test]
    fn lists_have_their_numbers_and_items_with_blocks() {
        let blocks = blocks("3. a\n4. b\n   - c\n\n   d\n");
        let BlockKind::List(list) = &blocks[0].kind else {
            panic!("{blocks:?}");
        };
        assert_eq!(list.start, Some(3));
        assert_eq!(list.items.len(), 2);
        assert_eq!(list.items[1].line, Some(1));
        assert!(matches!(
            texts(&list.items[1].blocks)[..],
            [
                BlockKind::Paragraph(_),
                BlockKind::List(List { start: None, .. }),
                BlockKind::Paragraph(_)
            ]
        ));
    }

    #[test]
    fn a_tight_list_has_text_and_no_paragraphs() {
        let blocks = blocks("- a\n- b\n");
        let BlockKind::List(list) = &blocks[0].kind else {
            panic!("{blocks:?}");
        };
        assert_eq!(
            texts(&list.items[0].blocks),
            [&BlockKind::Text(vec![plain("a")])]
        );
    }

    #[test]
    fn code_keeps_its_text_and_language() {
        let blocks = blocks("```rust\nfn a() {\n    <b>\n}\n```\n");
        assert_eq!(blocks[0].line, Some(0));
        assert_eq!(
            blocks[0].kind,
            BlockKind::Code {
                language: Some("rust".into()),
                text: "fn a() {\n    <b>\n}".into()
            }
        );
    }

    #[test]
    fn tables_have_a_head_and_sides() {
        let blocks = blocks("| a | b |\n|:-:|---|\n| 1 | 2 |\n");
        let BlockKind::Table(table) = &blocks[0].kind else {
            panic!("{blocks:?}");
        };
        assert!(!table.front_matter);
        assert_eq!(table.rows.len(), 2);
        assert!(table.rows[0].head && !table.rows[1].head);
        assert_eq!(table.rows[1].line, Some(2));
        let cell = &table.rows[1].cells[0];
        assert_eq!(cell.blocks[0].align, Align::Center);
        assert_eq!(cell.blocks[0].kind, BlockKind::Text(vec![plain("1")]));
        assert_eq!(table.rows[1].cells[1].blocks[0].align, Align::Left);
        assert!(table.rows[0].cells[0].header);
    }

    #[test]
    fn a_centered_div_centers_the_markdown_in_it() {
        let text = "<div align=\"center\">\n\n# Logo\n\n<img src=\"a.png\" width=\"200\" alt=\"A\">\n\n</div>\n\nafter\n";
        let blocks = blocks(text);
        assert_eq!(blocks[0].align, Align::Center);
        assert!(matches!(blocks[0].kind, BlockKind::Heading(1, _)));
        assert_eq!(blocks[1].align, Align::Center);
        let (BlockKind::Paragraph(inlines) | BlockKind::Text(inlines)) = &blocks[1].kind else {
            panic!("{blocks:?}");
        };
        assert_eq!(
            inlines[..],
            [Inline::Image(Image {
                src: "a.png".into(),
                alt: "A".into(),
                width: Some(Length::Pixels(200.0)),
                ..Image::default()
            })]
        );
        assert_eq!(blocks[2].align, Align::Left);
        assert_eq!(blocks[2].line, Some(8));
    }

    #[test]
    fn raw_html_has_its_line() {
        let blocks = blocks("a\n\n<p align=\"right\">b<br>c</p>\n");
        assert_eq!(blocks[1].line, Some(2));
        assert_eq!(blocks[1].align, Align::Right);
        assert_eq!(
            blocks[1].kind,
            BlockKind::Paragraph(vec![plain("b"), Inline::Break, plain("c")])
        );
    }

    #[test]
    fn details_have_a_summary_and_markdown() {
        let text = "<details open>\n<summary><b>More</b></summary>\n\n- a\n\n</details>\n\nb\n";
        let blocks = blocks(text);
        assert_eq!(blocks.len(), 2);
        let BlockKind::Details(details) = &blocks[0].kind else {
            panic!("{blocks:?}");
        };
        assert!(details.open);
        assert_eq!(
            texts(&details.summary),
            [&BlockKind::Text(vec![styled("More", |s| s.bold = true)])]
        );
        assert!(matches!(details.blocks[0].kind, BlockKind::List(_)));
    }

    #[test]
    fn keys_and_small_text_are_marked() {
        let blocks = blocks("<kbd>Ctrl</kbd> x<sup>2</sup> H<sub>2</sub>O <u>u</u> ~~s~~");
        let BlockKind::Paragraph(inlines) = &blocks[0].kind else {
            panic!("{blocks:?}");
        };
        assert_eq!(inlines[0], styled("Ctrl", |s| s.keyboard = true));
        assert_eq!(inlines[2], styled("2", |s| s.sup = true));
        assert_eq!(inlines[4], styled("2", |s| s.sub = true));
        assert_eq!(inlines[6], styled("u", |s| s.underline = true));
        assert_eq!(inlines[8], styled("s", |s| s.strike = true));
    }

    #[test]
    fn links_and_images_in_links_know_where_they_go() {
        let blocks = blocks("[a](b.md \"T\") [![i](c.png)](https://d.example)");
        let BlockKind::Paragraph(inlines) = &blocks[0].kind else {
            panic!("{blocks:?}");
        };
        let link = Arc::new(Link {
            href: "b.md".into(),
            title: Some("T".into()),
        });
        assert_eq!(inlines[0], styled("a", |s| s.link = Some(link.clone())));
        let Inline::Image(image) = &inlines[2] else {
            panic!("{inlines:?}");
        };
        assert_eq!(image.link.as_ref().unwrap().href, "https://d.example");
    }

    #[test]
    fn a_picture_has_an_image_for_dark_and_one_for_light() {
        let text = "<picture>\n<source media=\"(prefers-color-scheme: dark)\" srcset=\"d.png 1x, e.png 2x\">\n\
                    <source media=\"(prefers-color-scheme: light)\" srcset=\"l.png\">\n\
                    <img src=\"a.png\" height=\"50%\">\n</picture>\n";
        let blocks = blocks(text);
        let BlockKind::Text(inlines) = &blocks[0].kind else {
            panic!("{blocks:?}");
        };
        let Inline::Image(image) = &inlines[0] else {
            panic!("{inlines:?}");
        };
        assert_eq!(image.dark.as_deref(), Some("d.png"));
        assert_eq!(image.light.as_deref(), Some("l.png"));
        assert_eq!(image.height, Some(Length::Part(0.5)));
    }

    #[test]
    fn scripts_and_styles_do_not_show_and_unknown_tags_show_what_is_in_them() {
        let blocks = blocks(
            "<script>alert(1)</script>\n\n<style>a{}</style>\n\n<foo>bar</foo>\n\n<!-- no -->\n",
        );
        assert_eq!(blocks.len(), 1);
        let (BlockKind::Paragraph(inlines) | BlockKind::Text(inlines)) = &blocks[0].kind else {
            panic!("{blocks:?}");
        };
        assert_eq!(inlines[..], [plain("bar")]);
    }

    #[test]
    fn anchors_give_their_ids_to_the_block_they_are_in() {
        let blocks = blocks("<a name=\"top\"></a>\n\n# A <a id=\"b\"></a>\n");
        assert!(blocks[0].ids.contains(&"top".to_owned()), "{blocks:?}");
        assert!(blocks[0].ids.contains(&"b".to_owned()), "{blocks:?}");
    }

    #[test]
    fn front_matter_is_a_table_or_an_error() {
        let good = blocks("---\na: 1\n---\n");
        assert!(matches!(
            &good[0].kind,
            BlockKind::Table(Table {
                front_matter: true,
                ..
            })
        ));
        let bad = blocks("---\na: [\n---\n");
        assert!(matches!(&bad[0].kind, BlockKind::Error { title, .. }
            if title == "Failed to parse frontmatter"));
    }

    #[test]
    fn elements_nested_without_end_are_read() {
        let deep = "<div>".repeat(2_000) + "x";
        assert_eq!(blocks(&deep).len(), 1);
        let quotes = "> ".repeat(2_000) + "x";
        assert_eq!(blocks(&quotes).len(), 1);
    }

    #[test]
    fn a_table_ends_the_paragraph_it_is_in() {
        for text in [
            "<p align=\"center\"><table><tr><td>a</td></tr></table></p>\n",
            "<p align=\"center\">\n\n| a |\n|---|\n| b |\n",
        ] {
            let blocks = blocks(text);
            let table = |block: &Block| matches!(block.kind, BlockKind::Table(_));
            assert!(blocks.iter().any(table), "{blocks:?}");
        }
    }

    #[test]
    fn a_heading_keeps_the_text_of_the_blocks_in_it() {
        let blocks = blocks("<h1><center>My <b>Project</b></center><p id=\"x\">two</p></h1>\n");
        let [block] = &blocks[..] else {
            panic!("{blocks:?}");
        };
        assert_eq!(block.align, Align::Center);
        assert_eq!(block.ids, ["x"]);
        let expected = vec![
            plain("My "),
            styled("Project", |style| style.bold = true),
            Inline::Break,
            plain("two"),
        ];
        assert_eq!(block.kind, BlockKind::Heading(1, expected));
    }
}
