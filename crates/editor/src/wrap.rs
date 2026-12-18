//! Where a long line breaks when word wrap is on. Follows `createLineBreaks` in VS Code 1.150.0's
//! `src/vs/editor/common/viewModel/monospaceLineBreaksComputer.ts`, without injected text and
//! `wrapOnEscapedLineFeeds`. Offsets count chars, where VS Code counts UTF-16 units; a char that
//! takes two units is two columns wide in both.

use std::fmt;
use std::rc::Rc;

use crate::columns::is_full_width;

/// `editor.wordWrapBreakBeforeCharacters`.
pub const BREAK_BEFORE: &str = "([{‘“〈《「『【〔（［｛｢£¥＄￡￥+＋";
/// `editor.wordWrapBreakAfterCharacters`.
pub const BREAK_AFTER: &str = " \t})]?|/&.,;¢°′″‰℃、。｡､￠，．：；？！％・･ゝゞヽヾーァィゥェォッャュョヮヵヶぁぃぅぇぉっゃゅょゎゕゖㇰㇱㇲㇳㇴㇵㇶㇷㇸㇹㇺㇻㇼㇽㇾㇿ々〻ｧｨｩｪｫｬｭｮｯｰ”〉》」』】〕）］｝｣";

/// `editor.wrappingIndent`: how far the rest of a wrapped line is indented.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WrappingIndent {
    /// From the left edge.
    None,
    /// As far as the line itself.
    #[default]
    Same,
    /// One tab stop more.
    Indent,
    /// Two tab stops more.
    DeepIndent,
}

/// `editor.wrappingStrategy` `advanced`: how many columns wide each char is drawn, measured in the
/// font, where `simple` counts every char as one column and a full-width one as two. VS Code
/// measures whole lines in the DOM; this measures chars, and keeps the breaks of `simple`.
#[derive(Clone)]
pub struct CharWidths {
    /// Names the font, so that options stay equal while it does.
    pub key: String,
    pub measure: Rc<dyn Fn(char) -> f64>,
}

impl PartialEq for CharWidths {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key
    }
}

impl fmt::Debug for CharWidths {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("CharWidths").field(&self.key).finish()
    }
}

/// How lines are wrapped.
#[derive(Debug, Clone, PartialEq)]
pub struct WrapOptions {
    /// The column that a row may reach. At least 1.
    pub column: usize,
    pub tab_size: usize,
    /// How many columns a full-width character takes: its width over that of `x` in the font.
    pub full_width_columns: f64,
    /// Count full-width characters as two columns whatever the font says.
    pub two_cells: bool,
    pub indent: WrappingIndent,
    /// `editor.wordBreak` `keepAll`: no breaks within Chinese, Japanese and Korean text.
    pub keep_all: bool,
    pub break_before: String,
    pub break_after: String,
    /// Measured widths, for `editor.wrappingStrategy` `advanced`.
    pub widths: Option<CharWidths>,
}

impl WrapOptions {
    /// VS Code's defaults, wrapping at `column`.
    pub fn new(column: usize) -> Self {
        Self {
            column: column.max(1),
            tab_size: 4,
            full_width_columns: 2.0,
            two_cells: false,
            indent: WrappingIndent::Same,
            keep_all: false,
            break_before: BREAK_BEFORE.into(),
            break_after: BREAK_AFTER.into(),
            widths: None,
        }
    }
}

/// `ModelLineProjectionData`: where the rows of one line end.
#[derive(Debug, Clone, PartialEq)]
pub struct LineBreaks {
    /// The char offset where each row ends. The last is the length of the line.
    pub offsets: Vec<usize>,
    /// The visible column where each row ends.
    pub visible_columns: Vec<f64>,
    /// How many columns the rows after the first are indented.
    pub indent: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Class {
    None,
    BreakBefore,
    BreakAfter,
    /// Han and Kana.
    Ideographic,
}

fn class(c: char, options: &WrapOptions) -> Class {
    // As VS Code's `WrappingCharacterClassifier`: after the lists for the first 256 code points,
    // the ideographic ranges first.
    if (c as u32) >= 256
        && matches!(c, '\u{3040}'..='\u{30ff}' | '\u{3400}'..='\u{4dbf}' | '\u{4e00}'..='\u{9fff}')
    {
        return Class::Ideographic;
    }
    if options.break_after.contains(c) {
        Class::BreakAfter
    } else if options.break_before.contains(c) {
        Class::BreakBefore
    } else {
        Class::None
    }
}

/// Kinsoku Shori: no break after a leading character, such as an opening bracket, nor before a
/// trailing one, such as a period.
fn can_break(prev_class: Class, c: char, class: Class, keep_all: bool) -> bool {
    c != ' '
        && ((prev_class == Class::BreakAfter && class != Class::BreakAfter)
            || (prev_class != Class::BreakBefore && class == Class::BreakBefore)
            || (!keep_all && prev_class == Class::Ideographic && class != Class::BreakAfter)
            || (!keep_all && class == Class::Ideographic && prev_class != Class::BreakBefore))
}

fn full_width(options: &WrapOptions) -> f64 {
    if options.two_cells {
        2.0
    } else {
        options.full_width_columns
    }
}

fn tab_width(visible: f64, tab_size: usize) -> f64 {
    let tab_size = tab_size as f64;
    tab_size - visible % tab_size
}

/// `computeCharWidth`, for a char that takes one UTF-16 unit.
fn char_width(c: char, visible: f64, options: &WrapOptions) -> f64 {
    if c == '\t' {
        tab_width(visible, options.tab_size)
    } else if is_full_width(c) {
        full_width(options)
    } else if (c as u32) < 32 {
        // Control characters are drawn as wide pictures.
        options.full_width_columns
    } else if let Some(widths) = &options.widths {
        (widths.measure)(c)
    } else {
        1.0
    }
}

/// `computeWrappedTextIndentLength`
fn wrapped_indent(line: &str, options: &WrapOptions) -> usize {
    if options.indent == WrappingIndent::None {
        return 0;
    }
    let Some(text_start) = line.find(|c| c != ' ' && c != '\t') else {
        return 0;
    };
    let mut indent = 0.0;
    for c in line[..text_start].chars() {
        indent += if c == '\t' {
            tab_width(indent, options.tab_size)
        } else {
            1.0
        };
    }
    let extra = match options.indent {
        WrappingIndent::DeepIndent => 2,
        WrappingIndent::Indent => 1,
        _ => 0,
    };
    for _ in 0..extra {
        indent += tab_width(indent, options.tab_size);
    }
    // When only the indentation would fit, rows start at the left edge.
    if indent + full_width(options) > options.column as f64 {
        return 0;
    }
    indent as usize
}

/// `createLineBreaks`: where `line` breaks into rows of at most `options.column` columns, or
/// `None` when it fits in one.
pub fn line_breaks(line: &str, options: &WrapOptions) -> Option<LineBreaks> {
    let chars: Vec<char> = line.chars().collect();
    if chars.len() <= 1 {
        return None;
    }
    let keep_all = options.keep_all;
    let indent = wrapped_indent(line, options);
    let wrapped_width = (options.column - indent) as f64;
    // A char outside the Basic Multilingual Plane is two columns wide and never breaks.
    let width_of = |c: char, visible: f64| {
        if c.len_utf16() == 2 {
            2.0
        } else {
            char_width(c, visible, options)
        }
    };
    let class_of = |c: char| {
        if c.len_utf16() == 2 {
            Class::None
        } else {
            class(c, options)
        }
    };

    let mut offsets = Vec::new();
    let mut visible_columns = Vec::new();
    let (mut break_offset, mut break_visible) = (0, 0.0);
    let mut breaking_width = options.column as f64;

    let mut prev_class = class_of(chars[0]);
    let mut visible = width_of(chars[0], 0.0);
    for (i, &c) in chars.iter().enumerate().skip(1) {
        let class = class_of(c);
        let width = width_of(c, visible);
        if can_break(prev_class, c, class, keep_all) {
            break_offset = i;
            break_visible = visible;
        }
        visible += width;
        if visible > breaking_width {
            // The row has to end before `c` at the latest.
            if break_offset == 0 || visible - break_visible > wrapped_width {
                break_offset = i;
                break_visible = visible - width;
            }
            let row_start = offsets.last().copied().unwrap_or(0);
            if break_offset > row_start {
                offsets.push(break_offset);
                visible_columns.push(break_visible);
                breaking_width = break_visible + wrapped_width;
                break_offset = 0;
            }
        }
        prev_class = class;
    }
    if offsets.is_empty() {
        return None;
    }
    offsets.push(chars.len());
    visible_columns.push(visible);
    Some(LineBreaks {
        offsets,
        visible_columns,
        indent,
    })
}
