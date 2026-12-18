//! Bracket pairs: which brackets close which, how deep each is, and the queries on them. Follows
//! VS Code 1.150.0's `src/vs/editor/common/model/bracketPairsTextModelPart/bracketPairsTree/
//! {parser,bracketPairsTree}.ts` and `bracketPairsImpl.ts` (MIT, Copyright (c) Microsoft
//! Corporation).
//!
//! VS Code keeps a tree of the pairs that it updates with each edit. Here the pairs are found
//! again from the brackets of the whole text on another thread ([`BracketJob`]), and move with the
//! edits until then. The rules are the parser's: a closing bracket closes the innermost open
//! bracket it can close, and leaves the brackets opened inside that one unclosed; a closing bracket
//! no open bracket takes is unexpected; brackets deeper than 150 are text.

use buffer::{AppliedEdit, Position, Range, TextBuffer};
use syntax::{Bracket, BracketToken, Snapshot};

use crate::Editor;
use crate::columns::visible_column;
use crate::folding::moved;

/// Deeper than this, an opening bracket is text: VS Code's `level > 300`, two levels a pair.
const MAX_DEPTH: usize = 150;

/// Above this many chars, VS Code finds no bracket pairs (`canBuildAST`).
pub const MAX_BRACKET_CHARS: usize = 50_000 * 100;

/// The pairs of a text.
#[derive(Debug, Clone, Default)]
pub struct BracketPairs {
    /// In the order of their opening brackets.
    pairs: Vec<Node>,
    /// The brackets, in the order of the text.
    items: Vec<Item>,
}

#[derive(Debug, Clone, Copy)]
struct Node {
    open: Range,
    close: Option<Range>,
    /// After the closing bracket, or, unclosed, where the brackets inside end.
    end: Position,
    parent: Option<usize>,
    /// Its opening bracket.
    id: u8,
    /// Colored: unclosed, or closed by a bracket that colors it.
    colorize: bool,
    /// Pairs around it, and those of the same opening bracket.
    level: usize,
    level_of_type: usize,
    /// The same, counting only colored pairs.
    color_level: usize,
    color_level_of_type: usize,
    /// The least indentation of the lines from the one after the opening bracket to the one of the
    /// closing bracket, in visible columns: `computeMinIndentation`. Blank lines do not count.
    min_indent: Option<usize>,
    /// An edit touched one of its brackets: it waits to be found again.
    gone: bool,
}

#[derive(Debug, Clone, Copy)]
enum Item {
    Open(usize),
    Close(usize),
    /// A closing bracket no open bracket takes, in the pair it is in.
    Unexpected {
        range: Range,
        inside: Option<usize>,
        gone: bool,
    },
}

/// A pair, as VS Code's `BracketPairInfo`. `range` runs from the opening bracket to the end of the
/// pair. `level` counts all pairs around it, `level_of_type` those of the same opening bracket.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BracketPair {
    pub range: Range,
    pub open: Range,
    pub close: Option<Range>,
    pub level: usize,
    pub level_of_type: usize,
    /// For the guides: see `Node::min_indent`.
    pub min_indent: Option<usize>,
}

/// A bracket, as VS Code's `BracketInfo`: how deep it is, and whether it is unclosed or
/// unexpected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BracketInfo {
    pub range: Range,
    pub level: isize,
    pub level_of_type: usize,
    pub invalid: bool,
}

/// Whether two ranges meet: they overlap or touch.
fn meets(start: Position, end: Position, range: Range) -> bool {
    start <= range.end && end >= range.start
}

impl BracketPairs {
    /// The pairs of `tokens`, the brackets of `buffer` in order. Tabs are `tab_size` wide.
    pub fn parse(tokens: &[BracketToken], buffer: &TextBuffer, tab_size: usize) -> BracketPairs {
        let end = buffer.position_at(buffer.len_chars());
        let mut pairs: Vec<Node> = Vec::new();
        let mut items = Vec::with_capacity(tokens.len());
        // The open pairs, the innermost last, each with its id.
        let mut open: Vec<(usize, u8)> = Vec::new();
        for token in tokens {
            match token.bracket {
                Bracket::Opening(id) => {
                    if open.len() >= MAX_DEPTH {
                        continue;
                    }
                    pairs.push(Node {
                        open: token.range,
                        close: None,
                        end,
                        parent: open.last().map(|&(pair, _)| pair),
                        id,
                        colorize: true,
                        level: 0,
                        level_of_type: 0,
                        color_level: 0,
                        color_level_of_type: 0,
                        min_indent: None,
                        gone: false,
                    });
                    open.push((pairs.len() - 1, id));
                    items.push(Item::Open(pairs.len() - 1));
                }
                Bracket::Closing { closes, colorized } => {
                    let takes = open.iter().rposition(|&(_, id)| closes & (1 << id) != 0);
                    match takes {
                        Some(index) => {
                            // The pairs opened inside stay unclosed and end here.
                            for &(pair, _) in &open[index + 1..] {
                                pairs[pair].end = token.range.start;
                            }
                            let (pair, id) = open[index];
                            open.truncate(index);
                            let node = &mut pairs[pair];
                            node.close = Some(token.range);
                            node.end = token.range.end;
                            node.colorize = colorized & (1 << id) != 0;
                            items.push(Item::Close(pair));
                        }
                        None => items.push(Item::Unexpected {
                            range: token.range,
                            inside: open.last().map(|&(pair, _)| pair),
                            gone: false,
                        }),
                    }
                }
            }
        }
        // The levels, now that it is known which pairs are colored. A parent comes first.
        for index in 0..pairs.len() {
            let id = pairs[index].id;
            let (mut level, mut of_type, mut color, mut color_of_type) = (0, 0, 0, 0);
            let mut parent = pairs[index].parent;
            while let Some(p) = parent {
                let around = &pairs[p];
                level += 1;
                let same = around.id == id;
                of_type += usize::from(same);
                if around.colorize {
                    color += 1;
                    color_of_type += usize::from(same);
                }
                parent = around.parent;
            }
            let node = &mut pairs[index];
            node.level = level;
            node.level_of_type = of_type;
            node.color_level = color;
            node.color_level_of_type = color_of_type;
        }
        // The indentation of each line, for the guides.
        let indents: Vec<Option<usize>> = (1..=buffer.line_count())
            .map(|line| {
                let text = buffer.line(line);
                let first = text.chars().position(|c| c != ' ' && c != '\t')?;
                Some(visible_column(&text, first + 1, tab_size))
            })
            .collect();
        for node in &mut pairs {
            if let Some(close) = node.close {
                let lines = node.open.end.line + 1..=close.start.line;
                node.min_indent = lines.filter_map(|line| indents[line - 1]).min();
            }
        }
        BracketPairs { pairs, items }
    }

    /// The pairs that meet `range`, in the order of their opening brackets
    /// (`getBracketPairsInRange`).
    pub fn pairs_in(&self, range: Range) -> Vec<BracketPair> {
        // The last pair that opens before the range, and the pairs around it that reach it.
        let before = self
            .pairs
            .partition_point(|pair| pair.open.start < range.start);
        let mut around = Vec::new();
        let mut at = before.checked_sub(1);
        while let Some(index) = at {
            let pair = &self.pairs[index];
            if pair.end >= range.start {
                around.push(index);
            }
            at = pair.parent;
        }
        around.reverse();
        let after = self.pairs[before..]
            .iter()
            .take_while(|pair| pair.open.start <= range.end)
            .count();
        around
            .into_iter()
            .chain(before..before + after)
            .filter(|&index| !self.pairs[index].gone)
            .map(|index| self.pair(index))
            .collect()
    }

    fn pair(&self, index: usize) -> BracketPair {
        let node = &self.pairs[index];
        BracketPair {
            range: Range::between(node.open.start, node.end),
            open: node.open,
            close: node.close,
            level: node.level,
            level_of_type: node.level_of_type,
            min_indent: node.min_indent,
        }
    }

    /// The brackets that meet `range`, in order (`getBracketsInRange`). With `only_colorized`,
    /// the brackets of pairs that are not colored are left out and not counted.
    pub fn brackets_in(&self, range: Range, only_colorized: bool) -> Vec<BracketInfo> {
        let first = self
            .items
            .partition_point(|item| self.range_of(item).end < range.start);
        let mut found = Vec::new();
        for item in &self.items[first..] {
            let bracket = self.range_of(item);
            if bracket.start > range.end {
                break;
            }
            if !meets(bracket.start, bracket.end, range) {
                continue;
            }
            match *item {
                Item::Open(index) | Item::Close(index) => {
                    let pair = &self.pairs[index];
                    if pair.gone || (only_colorized && !pair.colorize) {
                        continue;
                    }
                    let (level, of_type) = if only_colorized {
                        (pair.color_level, pair.color_level_of_type)
                    } else {
                        (pair.level, pair.level_of_type)
                    };
                    found.push(BracketInfo {
                        range: bracket,
                        level: level as isize,
                        level_of_type: of_type,
                        invalid: matches!(item, Item::Open(_)) && pair.close.is_none(),
                    });
                }
                Item::Unexpected {
                    range: bracket,
                    inside,
                    gone,
                } => {
                    if gone {
                        continue;
                    }
                    // As deep as the brackets of the pair it is in.
                    let level = match inside {
                        Some(index) => {
                            let pair = &self.pairs[index];
                            if only_colorized {
                                pair.color_level + usize::from(pair.colorize)
                            } else {
                                pair.level + 1
                            }
                        }
                        None => 0,
                    };
                    found.push(BracketInfo {
                        range: bracket,
                        level: level as isize - 1,
                        level_of_type: 0,
                        invalid: true,
                    });
                }
            }
        }
        found
    }

    fn range_of(&self, item: &Item) -> Range {
        match *item {
            Item::Open(index) => self.pairs[index].open,
            Item::Close(index) => self.pairs[index].close.unwrap_or(self.pairs[index].open),
            Item::Unexpected { range, .. } => range,
        }
    }

    /// The pair whose bracket is at `at`, the one that starts last if two are (`matchBracket`).
    pub fn match_bracket(&self, at: Position) -> Option<(Range, Range)> {
        let contains = |range: Range| range.start <= at && at <= range.end;
        self.pairs_in(Range::between(at, at))
            .into_iter()
            .filter_map(|pair| {
                let close = pair.close?;
                let bracket = if contains(pair.open) {
                    pair.open
                } else if contains(close) {
                    close
                } else {
                    return None;
                };
                Some((bracket.start, pair.open, close))
            })
            // The last of the greatest.
            .fold(
                None,
                |best: Option<(Position, Range, Range)>, candidate| match best {
                    Some(best) if best.0 > candidate.0 => Some(best),
                    _ => Some(candidate),
                },
            )
            .map(|(_, open, close)| (open, close))
    }

    /// The innermost closed pair around `at`, not at its edges (`findEnclosingBrackets`).
    pub fn enclosing(&self, at: Position) -> Option<(Range, Range)> {
        self.pairs_in(Range::between(at, at))
            .into_iter()
            .rev()
            .find(|pair| pair.close.is_some() && pair.range.start < at && at < pair.range.end)
            .map(|pair| (pair.open, pair.close.unwrap_or(pair.open)))
    }

    /// The first bracket that ends after `at`, unexpected ones left out (`getFirstBracketAfter`).
    pub fn first_after(&self, at: Position) -> Option<Range> {
        let first = self
            .items
            .partition_point(|item| self.range_of(item).end <= at);
        self.items[first..]
            .iter()
            .find(|item| self.is_bracket(item))
            .map(|item| self.range_of(item))
    }

    /// The last bracket that starts before `at`, unexpected ones left out
    /// (`getFirstBracketBefore`).
    pub fn first_before(&self, at: Position) -> Option<Range> {
        let end = self
            .items
            .partition_point(|item| self.range_of(item).start < at);
        self.items[..end]
            .iter()
            .rev()
            .find(|item| self.is_bracket(item))
            .map(|item| self.range_of(item))
    }

    fn is_bracket(&self, item: &Item) -> bool {
        match *item {
            Item::Open(index) | Item::Close(index) => !self.pairs[index].gone,
            Item::Unexpected { .. } => false,
        }
    }

    /// The text changed: the brackets move with it, and those an edit touches are left out.
    fn edited(&mut self, edits: &[AppliedEdit]) {
        let touched = |bracket: Range| {
            edits.iter().any(|edit| {
                let old = edit.old_range;
                if old.start == old.end {
                    bracket.start < old.start && old.start < bracket.end
                } else {
                    old.start < bracket.end && old.end > bracket.start
                }
            })
        };
        // A bracket is on one line: it moves with its start.
        let move_range = |bracket: Range| {
            let start = moved(bracket.start, edits, false);
            Range::new(
                start.line,
                start.column,
                start.line,
                start.column + bracket.end.column - bracket.start.column,
            )
        };
        for pair in &mut self.pairs {
            if touched(pair.open) || pair.close.is_some_and(touched) {
                pair.gone = true;
            }
            pair.open = move_range(pair.open);
            pair.close = pair.close.map(move_range);
            // A closed pair ends with its closing bracket: text typed after it is not inside.
            pair.end = match pair.close {
                Some(close) => close.end,
                None => moved(pair.end, edits, false),
            };
        }
        for item in &mut self.items {
            if let Item::Unexpected { range, gone, .. } = item {
                *gone |= touched(*range);
                *range = move_range(*range);
            }
        }
    }
}

/// The bracket pairs of an editor.
#[derive(Debug, Clone, Default)]
pub(crate) struct BracketState {
    pairs: Option<BracketPairs>,
    /// The text changed since the pairs were found.
    stale: bool,
    /// A job is running for this version of the text.
    running: Option<u64>,
    /// Goes up when the language changes: the pairs of a job started before are not taken.
    generation: u64,
}

/// Finds the bracket pairs of a snapshot of the text. Runs on any thread.
#[derive(Debug)]
pub struct BracketJob {
    buffer: TextBuffer,
    syntax: Snapshot,
    tab_size: usize,
    version: u64,
    generation: u64,
}

/// The pairs a [`BracketJob`] found, for [`Editor::brackets_found`].
#[derive(Debug)]
pub struct FoundBrackets {
    version: u64,
    generation: u64,
    pairs: BracketPairs,
}

impl BracketJob {
    pub fn run(self) -> FoundBrackets {
        let tokens = self.syntax.bracket_tokens(&self.buffer);
        FoundBrackets {
            version: self.version,
            generation: self.generation,
            pairs: BracketPairs::parse(&tokens, &self.buffer, self.tab_size),
        }
    }
}

impl Editor {
    /// The bracket pairs, once found. None without a language, and for text too large.
    pub fn bracket_pairs(&self) -> Option<&BracketPairs> {
        self.brackets.pairs.as_ref()
    }

    /// Whether the pairs need finding again and no job is running.
    pub fn brackets_stale(&self) -> bool {
        self.brackets.stale && self.brackets.running.is_none()
    }

    /// A job that finds the pairs of the text as it is now, if they need finding and the syntax
    /// tree is up to date. Hand the result to [`Editor::brackets_found`].
    pub fn bracket_job(&mut self) -> Option<BracketJob> {
        if !self.brackets_stale() || self.buffer().len_chars() > MAX_BRACKET_CHARS {
            return None;
        }
        let syntax = self.syntax.as_ref()?.snapshot()?;
        let version = self.version();
        self.brackets.running = Some(version);
        Some(BracketJob {
            buffer: self.buffer().clone(),
            syntax,
            tab_size: self.tab_size(),
            version,
            generation: self.brackets.generation,
        })
    }

    /// Finds the pairs now, on this thread: for tests.
    pub fn refresh_brackets(&mut self) {
        if let Some(job) = self.bracket_job() {
            let found = job.run();
            self.brackets_found(found);
        }
    }

    /// Takes the pairs of a finished [`BracketJob`]. When the text changed meanwhile, they are
    /// found again.
    pub fn brackets_found(&mut self, found: FoundBrackets) {
        if found.generation != self.brackets.generation {
            return;
        }
        self.brackets.running = None;
        if found.version == self.version() {
            self.brackets.stale = false;
            self.brackets.pairs = Some(found.pairs);
        }
    }

    /// The text changed: the pairs move with it until they are found again.
    pub(crate) fn brackets_text_changed(&mut self, edits: &[AppliedEdit]) {
        if self.syntax.is_none() {
            return;
        }
        self.brackets.stale = true;
        if self.buffer().len_chars() > MAX_BRACKET_CHARS {
            // As VS Code drops its tree; they are found again when the text is small enough.
            self.brackets.pairs = None;
        } else if let Some(pairs) = &mut self.brackets.pairs {
            pairs.edited(edits);
        }
    }

    /// The width of a tab changed: the pairs are found again, for the indentation of the guides.
    /// A job started before measures with the old width: its pairs are not taken.
    pub(crate) fn brackets_indentation_changed(&mut self) {
        self.brackets.stale = self.syntax.is_some();
        self.brackets.running = None;
        self.brackets.generation += 1;
    }

    /// The text changed everywhere, or the language changed: the pairs are found again.
    pub(crate) fn brackets_reset(&mut self) {
        self.brackets = BracketState {
            stale: self.syntax.is_some(),
            generation: self.brackets.generation + 1,
            ..BracketState::default()
        };
    }
}
