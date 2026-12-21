//! Editor rules that need no window: cursors, selections, typing, settings, layout, scrolling and
//! how a line is shown. Later also find and replace, and word wrap.

mod bracket_guides;
mod bracket_matching;
mod bracket_pairs;
mod clipboard;
mod column_select;
mod columns;
mod cursor;
mod cursors;
mod display;
mod edit;
mod editor;
mod find;
mod fold_ranges;
mod folding;
mod guess;
mod highlighting;
mod indent;
mod indent_folds;
mod indent_guides;
mod layout;
mod motion;
mod multi_cursor;
mod options;
mod pointer;
mod replace;
mod scroll;
mod scrollbar;
mod search;
mod shared;
mod sticky;
mod typing;
mod view_lines;
mod words;
mod wrap;

pub use bracket_guides::{BracketGuide, BracketGuides, GuideLine, Horizontal};
pub use bracket_pairs::{
    BracketInfo, BracketJob, BracketPair, BracketPairs, FoundBrackets, MAX_BRACKET_CHARS,
};
pub use clipboard::Clip;
pub use cursor::Unit;
pub use display::{
    MAX_LINE_CHARS, display_columns, display_columns_from, display_offset, display_offset_from,
    display_offsets_from, display_text, display_text_from,
};
pub use editor::Editor;
pub use find::{
    FindArgs, FindChange, FindFocus, FindHighlights, FindStart, FindState, FindToggle,
    MATCHES_LIMIT, RESEARCH_DELAY, Seed,
};
pub use fold_ranges::{FoldKind, FoldRange, FoldRegions, FoldSource, RawFold, sanitize_ranges};
pub use folding::{FoldJob, FoundFolds};
pub use indent_folds::{FoldMarkers, indent_ranges};
pub use indent_guides::{ActiveIndentGuide, active_indent_guide, line_indent_guides};
pub use layout::{EditorLayout, LayoutInput};
pub use motion::Motion;
pub use options::{
    AutoFindInSelection, EditorOptions, FindOptions, FoldingStrategy, FontOptions,
    HighlightActiveIndentation, LineNumbers, MatchBrackets, SeedSearchString, ShowFoldingControls,
    StickyModel, StickyScrollOptions, WordWrap, WrappingStrategy,
};
pub use replace::{ReplacePattern, ReplacePiece, with_case_preserved};
pub use scroll::{
    Scroll, ScrollSize, drag_scroll_speed, reveal, visible_lines, wheel_pixels, wheel_scroll,
};
pub use scrollbar::Scrollbar;
pub use search::{
    FindMatch, SearchData, SearchParams, escape_regex, find_matches, find_next_match,
    find_previous_match, is_multiline_regex_source, is_valid_match,
};
pub use sticky::{
    FoundSticky, OutlineJob, StickyCandidate, StickyElement, StickyJob, StickyLines, StickyRange,
};
pub use view_lines::{Affinity, ViewPosition, ViewRow};
pub use words::WordStop;
pub use wrap::{
    BREAK_AFTER, BREAK_BEFORE, CharWidths, LineBreaks, WrapOptions, WrappingIndent, line_breaks,
};
