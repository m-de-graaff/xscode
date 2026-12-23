//! Markdown as VS Code's preview reads it, without drawing it: [`render`] makes the HTML that
//! VS Code 1.150.0's `extensions/markdown-language-features/src/markdownEngine.ts` makes (MIT,
//! Copyright (c) Microsoft Corporation), with the line of every block, and [`parse`] reads that
//! HTML, with the raw HTML of the document in it, into the [`Block`]s the preview draws.

mod front_matter;
mod html;
mod lines;
mod render;
mod same;
mod slug;

pub use html::{
    Align, Block, BlockKind, Cell, Details, Image, Inline, Item, Length, Link, List, Row, Style,
    Table, line_of_id,
};
pub use lines::{Drawn, Lines, line_at, offset_of};
pub use render::render;
pub use slug::{SlugBuilder, slug};

/// `markdown.preview.frontMatter`: how the YAML at the start of a file shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FrontMatter {
    Hide,
    CodeBlock,
    #[default]
    Table,
}

/// The settings that change what the preview reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Options {
    /// `markdown.preview.breaks`: a line break in a paragraph is one in the preview.
    pub breaks: bool,
    /// `markdown.preview.linkify`: text like a URL is a link.
    pub linkify: bool,
    /// `markdown.preview.typographer`: curly quotes, dashes and signs such as `(c)`.
    pub typographer: bool,
    pub front_matter: FrontMatter,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            breaks: false,
            linkify: true,
            typographer: false,
            front_matter: FrontMatter::Table,
        }
    }
}

/// The blocks of a Markdown document.
pub fn parse(text: &str, options: &Options) -> Vec<Block> {
    html::read(&render(text, options))
}
