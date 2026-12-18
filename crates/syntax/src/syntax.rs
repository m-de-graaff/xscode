//! The syntax tree of a text, kept up to date while it is edited. Parsing runs elsewhere, on a
//! snapshot of the text ([`ParseJob`]); until it is done, the old tree, moved by the edits,
//! colors the text.

use std::cell::RefCell;
use std::ops::Range;

use buffer::{TextBuffer, TextChange};
use tree_sitter::{InputEdit, ParseOptions, Parser, Point, Tree};

use crate::Language;
use crate::folds::Snapshot;
use crate::highlight::{Span, highlights};

/// The tree of one text.
#[derive(Debug)]
pub struct Syntax {
    language: Language,
    /// The latest tree, moved by the edits since it was parsed.
    tree: Option<Tree>,
    /// The tree does not match the text: it needs a parse.
    stale: bool,
    /// A parse is running.
    running: bool,
    /// The edits since the running parse took its snapshot, for its tree. `None` when the text
    /// changed in a way that needs a whole new parse.
    since: Option<Vec<InputEdit>>,
    /// The last highlights, of these lines, while the tree did not change: a view draws the same
    /// lines many times.
    cache: RefCell<Option<Cached>>,
}

/// Lines, and their highlights.
type Cached = (Range<usize>, Vec<Vec<Span>>);

/// A parse of a snapshot of the text. Runs on any thread.
#[derive(Debug)]
pub struct ParseJob {
    language: Language,
    buffer: TextBuffer,
    old: Option<Tree>,
}

/// A finished parse, for [`Syntax::parsed`].
#[derive(Debug)]
pub struct Parsed {
    tree: Tree,
}

impl Syntax {
    /// Nothing is parsed until the first [`ParseJob`] is done.
    pub fn new(language: Language) -> Self {
        Self {
            language,
            tree: None,
            stale: true,
            running: false,
            since: Some(Vec::new()),
            cache: RefCell::new(None),
        }
    }

    pub fn language(&self) -> Language {
        self.language
    }

    /// Whether the tree matches the text.
    pub fn is_parsed(&self) -> bool {
        self.tree.is_some() && !self.stale
    }

    /// The text changed by `changes`, ordered by their place in the text. `after` is the text
    /// after them.
    pub fn edited(&mut self, after: &TextBuffer, changes: &[TextChange]) {
        let mut changes: Vec<&TextChange> = changes.iter().collect();
        changes.sort_by_key(|change| change.new_position);
        self.cache.replace(None);
        for change in changes {
            let edit = input_edit(after, change);
            if let Some(tree) = &mut self.tree {
                tree.edit(&edit);
            }
            if self.running
                && let Some(since) = &mut self.since
            {
                since.push(edit);
            }
        }
        self.stale = true;
    }

    /// The text changed everywhere, as when its line endings change: the next parse starts over.
    pub fn reset(&mut self) {
        self.cache.replace(None);
        self.tree = None;
        self.stale = true;
        if self.running {
            self.since = None;
        }
    }

    /// A parse of `buffer`, the text as it is now, unless the tree is up to date or a parse is
    /// running. Hand the result to [`Syntax::parsed`].
    pub fn parse_job(&mut self, buffer: &TextBuffer) -> Option<ParseJob> {
        if self.running || !self.stale {
            return None;
        }
        self.running = true;
        self.stale = false;
        self.since = Some(Vec::new());
        Some(ParseJob {
            language: self.language,
            // Cheap: a clone shares the text.
            buffer: buffer.clone(),
            old: self.tree.clone(),
        })
    }

    /// Takes the tree of a finished [`ParseJob`], moved by the edits made while it ran.
    pub fn parsed(&mut self, parsed: Parsed) {
        self.running = false;
        // The text changed everywhere meanwhile: the tree is of nothing now.
        let Some(edits) = self.since.take() else {
            self.stale = true;
            return;
        };
        let mut tree = parsed.tree;
        for edit in &edits {
            tree.edit(edit);
        }
        self.tree = Some(tree);
        self.cache.replace(None);
    }

    /// The highlights of `lines` (from 1, the end not included), one list per line. Empty lists
    /// before the first parse.
    ///
    /// `buffer` must be the text the tree was last told of.
    pub fn highlights(&self, buffer: &TextBuffer, lines: Range<usize>) -> Vec<Vec<Span>> {
        let Some(tree) = &self.tree else {
            return vec![Vec::new(); lines.len()];
        };
        // The lines drawn, or one of them, for a click.
        if let Some((cached, spans)) = &*self.cache.borrow()
            && cached.start <= lines.start
            && lines.end <= cached.end
        {
            return spans[lines.start - cached.start..lines.end - cached.start].to_vec();
        }
        let spans = highlights(tree, self.language, buffer, lines.clone());
        self.cache.replace(Some((lines, spans.clone())));
        spans
    }

    /// The tree, while it matches the text: for folding on another thread.
    pub fn snapshot(&self) -> Option<Snapshot> {
        let tree = self
            .tree
            .as_ref()
            .filter(|_| !self.stale && !self.running)?;
        Some(Snapshot {
            language: self.language,
            // Cheap: a clone shares the tree.
            tree: tree.clone(),
        })
    }

    /// The tree as an S-expression, for tests.
    pub fn sexp(&self) -> Option<String> {
        self.tree.as_ref().map(|tree| tree.root_node().to_sexp())
    }
}

impl ParseJob {
    /// Parses the snapshot, reusing what is the same in the old tree.
    pub fn run(self) -> Parsed {
        // The highlight query compiles once, in tens of milliseconds: here rather than when the
        // text is drawn.
        self.language.highlights();
        let mut parser = Parser::new();
        // The grammars are built with this tree-sitter, and a test sets each one.
        parser
            .set_language(&self.language.grammar())
            .expect("a grammar of this tree-sitter version");
        let buffer = &self.buffer;
        let mut read = |byte: usize, _: Point| buffer.text_from_byte(byte).as_bytes();
        let tree = parser
            .parse_with_options(&mut read, self.old.as_ref(), None::<ParseOptions>)
            // Only a cancelled parse gives no tree, and nothing cancels it.
            .expect("a parse without cancel");
        Parsed { tree }
    }
}

/// The edit of one change. `after` is the text after all changes of the edit; the changes before
/// this one are already applied to the tree, so its start is the same in both texts.
fn input_edit(after: &TextBuffer, change: &TextChange) -> InputEdit {
    let start_byte = after.char_to_byte(change.new_position);
    let start_position = point_at(after, start_byte);
    InputEdit {
        start_byte,
        old_end_byte: start_byte + change.old_text.len(),
        new_end_byte: start_byte + change.new_text.len(),
        start_position,
        old_end_position: advance(start_position, &change.old_text),
        new_end_position: advance(start_position, &change.new_text),
    }
}

fn point_at(buffer: &TextBuffer, byte: usize) -> Point {
    let line = buffer.byte_to_line(byte);
    Point::new(line - 1, byte - buffer.line_to_byte(line))
}

/// The point after `text` when it starts at `start`. Lines end as in the buffer: at `\r\n`, `\r`
/// or `\n`.
fn advance(start: Point, text: &str) -> Point {
    let mut point = start;
    let mut bytes = text.bytes().peekable();
    while let Some(byte) = bytes.next() {
        match byte {
            b'\r' => {
                bytes.next_if_eq(&b'\n');
                point = Point::new(point.row + 1, 0);
            }
            b'\n' => point = Point::new(point.row + 1, 0),
            _ => point.column += 1,
        }
    }
    point
}
