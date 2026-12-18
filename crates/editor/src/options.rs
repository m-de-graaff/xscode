//! Editor settings, with VS Code 1.150.0's defaults and limits. Follows
//! `src/vs/editor/common/config/fontInfo.ts` and `editorOptions.ts`. The `settings` crate
//! reads them from `settings.json`.

use crate::bracket_guides::BracketGuides;
use crate::wrap::WrappingIndent;

const DEFAULT_FAMILIES: [&str; 2] = ["Consolas", "Courier New"];
const DEFAULT_FONT_SIZE: f32 = 14.0;
const GOLDEN_LINE_HEIGHT_RATIO: f32 = 1.35;
const MINIMUM_LINE_HEIGHT: f32 = 8.0;

/// `editor.lineNumbers`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineNumbers {
    Off,
    On,
    /// How far each line is from the cursor.
    Relative,
    /// The cursor's line, every tenth line and the last line.
    Interval,
}

impl LineNumbers {
    /// The number to show at a line. `cursor` is the line of the primary cursor.
    pub fn at(self, line: usize, cursor: usize, line_count: usize) -> Option<usize> {
        match self {
            LineNumbers::Off => None,
            LineNumbers::On => Some(line),
            LineNumbers::Relative if line == cursor => Some(line),
            LineNumbers::Relative => Some(line.abs_diff(cursor)),
            LineNumbers::Interval => {
                let shown = line == cursor || line.is_multiple_of(10) || line == line_count;
                shown.then_some(line)
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EditorOptions {
    pub font: FontOptions,
    pub line_numbers: LineNumbers,
    pub tab_size: usize,
    /// `editor.indentSize`: the width of one step. `None` is the tab size.
    pub indent_size: Option<usize>,
    /// `editor.insertSpaces`: indent with spaces.
    pub insert_spaces: bool,
    /// `editor.detectIndentation`: an editor takes the three settings above from its text, where
    /// that has indentation.
    pub detect_indentation: bool,
    /// `editor.useTabStops`: Backspace and Shift+Tab remove whitespace up to a tab stop.
    pub use_tab_stops: bool,
    /// `editor.trimAutoWhitespace`: remove indentation that Enter or Tab added when the cursor
    /// leaves it unused.
    pub trim_auto_whitespace: bool,
    /// `editor.wordSeparators`.
    pub word_separators: String,
    /// `editor.emptySelectionClipboard`: copy the whole line when nothing is selected.
    pub empty_selection_clipboard: bool,
    /// `editor.multiCursorPaste` is `spread`: one line per cursor when the numbers match.
    pub spread_paste: bool,
    pub scroll_beyond_last_line: bool,
    /// `editor.wordWrap`.
    pub word_wrap: WordWrap,
    /// `editor.wordWrapColumn`: where lines wrap with `wordWrapColumn` and `bounded`.
    pub word_wrap_column: usize,
    /// `editor.wrappingIndent`.
    pub wrapping_indent: WrappingIndent,
    /// `editor.wrappingStrategy`.
    pub wrapping_strategy: WrappingStrategy,
    /// `editor.wordBreak` `keepAll`: no breaks within Chinese, Japanese and Korean text.
    pub word_break_keep_all: bool,
    /// `editor.wordWrapBreakBeforeCharacters`.
    pub break_before: String,
    /// `editor.wordWrapBreakAfterCharacters`.
    pub break_after: String,
    /// `editor.find.*`.
    pub find: FindOptions,
    /// `editor.folding`.
    pub folding: bool,
    /// `editor.foldingStrategy`.
    pub folding_strategy: FoldingStrategy,
    /// `editor.foldingHighlight`: a background behind folded lines.
    pub folding_highlight: bool,
    /// `editor.foldingMaximumRegions`: at most this many ranges fold, from 10 to 65000.
    pub folding_maximum_regions: usize,
    /// `editor.foldingImportsByDefault`.
    pub folding_imports_by_default: bool,
    /// `editor.showFoldingControls`.
    pub show_folding_controls: ShowFoldingControls,
    /// `editor.unfoldOnClickAfterEndOfLine`.
    pub unfold_on_click_after_end_of_line: bool,
    /// `editor.guides.indentation`.
    pub indent_guides: bool,
    /// `editor.guides.highlightActiveIndentation`.
    pub highlight_active_indentation: HighlightActiveIndentation,
    /// `editor.matchBrackets`.
    pub match_brackets: MatchBrackets,
    /// `editor.bracketPairColorization.enabled`.
    pub bracket_pair_colorization: bool,
    /// `editor.bracketPairColorization.independentColorPoolPerBracketType`: each kind of bracket
    /// counts its own levels.
    pub independent_color_pool: bool,
    /// `editor.guides.bracketPairs`.
    pub bracket_pair_guides: BracketGuides,
    /// `editor.guides.bracketPairsHorizontal`.
    pub bracket_pair_guides_horizontal: BracketGuides,
    /// `editor.guides.highlightActiveBracketPair`.
    pub highlight_active_bracket_pair: bool,
    /// `editor.stickyScroll.*`.
    pub sticky_scroll: StickyScrollOptions,
}

impl Default for EditorOptions {
    fn default() -> Self {
        Self {
            font: FontOptions::default(),
            line_numbers: LineNumbers::On,
            tab_size: 4,
            indent_size: None,
            insert_spaces: true,
            detect_indentation: true,
            use_tab_stops: true,
            trim_auto_whitespace: true,
            word_separators: r#"`~!@#$%^&*()-=+[{]}\|;:'",.<>/?"#.into(),
            empty_selection_clipboard: true,
            spread_paste: true,
            scroll_beyond_last_line: true,
            word_wrap: WordWrap::Off,
            word_wrap_column: 80,
            wrapping_indent: WrappingIndent::Same,
            wrapping_strategy: WrappingStrategy::Simple,
            word_break_keep_all: false,
            break_before: crate::BREAK_BEFORE.into(),
            break_after: crate::BREAK_AFTER.into(),
            find: FindOptions::default(),
            folding: true,
            folding_strategy: FoldingStrategy::Auto,
            folding_highlight: true,
            folding_maximum_regions: 5000,
            folding_imports_by_default: false,
            show_folding_controls: ShowFoldingControls::Mouseover,
            unfold_on_click_after_end_of_line: false,
            indent_guides: true,
            highlight_active_indentation: HighlightActiveIndentation::On,
            match_brackets: MatchBrackets::Always,
            bracket_pair_colorization: true,
            independent_color_pool: false,
            bracket_pair_guides: BracketGuides::Off,
            bracket_pair_guides_horizontal: BracketGuides::Active,
            highlight_active_bracket_pair: true,
            sticky_scroll: StickyScrollOptions::default(),
        }
    }
}

/// `editor.stickyScroll.*`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StickyScrollOptions {
    /// `enabled`.
    pub enabled: bool,
    /// `maxLineCount`: at most this many lines stick, from 1 to 20.
    pub max_line_count: usize,
    /// `defaultModel`.
    pub default_model: StickyModel,
    /// `scrollWithEditor`: the lines scroll sideways with the text.
    pub scroll_with_editor: bool,
}

impl Default for StickyScrollOptions {
    fn default() -> Self {
        Self {
            enabled: true,
            max_line_count: 5,
            default_model: StickyModel::Outline,
            scroll_with_editor: true,
        }
    }
}

/// `editor.stickyScroll.defaultModel`: where the scopes come from first. Each falls back on the
/// ones after it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StickyModel {
    /// `outlineModel`: the symbols of the outline.
    Outline,
    /// `foldingProviderModel`: the foldable ranges of the syntax tree.
    FoldingProvider,
    /// `indentationModel`: the foldable ranges of the indentation.
    Indentation,
}

/// `editor.foldingStrategy`: where the foldable ranges come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FoldingStrategy {
    /// The syntax tree, where the language has a grammar, else the indentation.
    Auto,
    Indentation,
}

/// `editor.showFoldingControls`: when the gutter shows the folding controls.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShowFoldingControls {
    Always,
    /// Never, and the gutter is narrower.
    Never,
    /// Folded ranges always, the others while the mouse is over the gutter.
    Mouseover,
}

/// `editor.guides.highlightActiveIndentation`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HighlightActiveIndentation {
    Off,
    On,
    /// Also where bracket pair guides are highlighted (P17).
    Always,
}

/// `editor.matchBrackets`: which brackets are highlighted at a cursor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatchBrackets {
    Never,
    /// The pair of a bracket next to the cursor.
    Near,
    /// That, or else the pair around the cursor.
    Always,
}

/// `editor.wordWrap`: where long lines wrap.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WordWrap {
    /// They do not.
    Off,
    /// At the edge of the view.
    On,
    /// At `editor.wordWrapColumn`.
    WordWrapColumn,
    /// At the edge of the view or `editor.wordWrapColumn`, whichever comes first.
    Bounded,
}

impl WordWrap {
    /// Whether lines wrap at the edge of the view: `isViewportWrapping`.
    pub fn at_viewport(self) -> bool {
        matches!(self, Self::On | Self::Bounded)
    }

    /// The column lines wrap at, in a view this many pixels wide, or `None` when they do not.
    /// Follows `computeLayout` in VS Code's `editorOptions.ts`, without the minimap and the word
    /// wrap indicator: two pixels stay free for the cursor.
    pub fn column(
        self,
        word_wrap_column: usize,
        content_width: f64,
        scrollbar_width: f64,
        char_width: f64,
    ) -> Option<usize> {
        let viewport = ((content_width - scrollbar_width - 2.0) / char_width).floor();
        let viewport = viewport.max(1.0) as usize;
        match self {
            Self::Off => None,
            Self::On => Some(viewport),
            Self::WordWrapColumn => Some(word_wrap_column),
            Self::Bounded => Some(viewport.min(word_wrap_column)),
        }
    }
}

/// `editor.find.seedSearchStringFromSelection`: what Ctrl+F puts in the find input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeedSearchString {
    Never,
    /// The selection, or the word at the cursor.
    Always,
    /// Only a selection.
    Selection,
}

/// `editor.find.autoFindInSelection`: when Ctrl+F turns on Find in Selection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AutoFindInSelection {
    Never,
    Always,
    /// When the selection spans lines.
    Multiline,
}

/// The `editor.find.*` settings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FindOptions {
    /// `cursorMoveOnType`: typing in the find input selects the next match.
    pub cursor_move_on_type: bool,
    /// `findOnType`: typing in the find input searches.
    pub find_on_type: bool,
    pub seed_search_string_from_selection: SeedSearchString,
    pub auto_find_in_selection: AutoFindInSelection,
    /// `loop`: Find Next goes from the last match to the first.
    pub loop_search: bool,
    /// `closeOnResult`: Enter in the find input closes it once it lands on a match.
    pub close_on_result: bool,
}

impl Default for FindOptions {
    fn default() -> Self {
        Self {
            cursor_move_on_type: true,
            find_on_type: true,
            seed_search_string_from_selection: SeedSearchString::Always,
            auto_find_in_selection: AutoFindInSelection::Never,
            loop_search: true,
            close_on_result: false,
        }
    }
}

/// The font settings as written by the user. The methods apply VS Code's limits.
#[derive(Debug, Clone, PartialEq)]
pub struct FontOptions {
    /// A list as in CSS: `'Fira Code', Consolas, monospace`.
    pub family: String,
    pub size: f32,
    pub weight: f32,
    /// 0: from the font size. Below 8: times the font size. Otherwise in pixels.
    pub line_height: f32,
    pub ligatures: bool,
}

impl Default for FontOptions {
    fn default() -> Self {
        Self {
            family: "Consolas, 'Courier New', monospace".into(),
            size: DEFAULT_FONT_SIZE,
            weight: 400.0,
            line_height: 0.0,
            ligatures: false,
        }
    }
}

impl FontOptions {
    /// The families to try, in order, ending with the defaults. `monospace` is dropped: it is a
    /// CSS keyword, not a Windows font.
    pub fn families(&self) -> Vec<String> {
        let named = self
            .family
            .split(',')
            .map(|name| name.trim().trim_matches(['"', '\'']))
            .filter(|name| !name.is_empty() && !name.eq_ignore_ascii_case("monospace"));
        let mut families: Vec<String> = Vec::new();
        for name in named.chain(DEFAULT_FAMILIES) {
            if !families
                .iter()
                .any(|known| known.eq_ignore_ascii_case(name))
            {
                families.push(name.to_owned());
            }
        }
        families
    }

    pub fn size_px(&self) -> f32 {
        if self.size == 0.0 {
            return DEFAULT_FONT_SIZE;
        }
        self.size.clamp(6.0, 100.0)
    }

    /// VS Code allows 1000; DirectWrite stops at 999.
    pub fn weight_value(&self) -> f32 {
        self.weight.clamp(1.0, 999.0)
    }

    pub fn line_height_px(&self) -> f32 {
        let set = self.line_height.clamp(0.0, 150.0);
        let height = if set == 0.0 {
            GOLDEN_LINE_HEIGHT_RATIO * self.size_px()
        } else if set < MINIMUM_LINE_HEIGHT {
            set * self.size_px()
        } else {
            set
        };
        height.round().max(MINIMUM_LINE_HEIGHT)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line_height(size: f32, line_height: f32) -> f32 {
        FontOptions {
            size,
            line_height,
            ..Default::default()
        }
        .line_height_px()
    }

    #[test]
    fn line_height_follows_the_font_size_unless_set() {
        assert_eq!(line_height(14.0, 0.0), 19.0);
        assert_eq!(line_height(12.0, 0.0), 16.0);
        assert_eq!(
            line_height(14.0, 1.5),
            21.0,
            "below 8 it multiplies the font size"
        );
        assert_eq!(line_height(14.0, 24.0), 24.0, "from 8 it is in pixels");
        assert_eq!(line_height(14.0, 0.1), 8.0, "never below 8 pixels");
        assert_eq!(line_height(14.0, 900.0), 150.0);
    }

    #[test]
    fn size_and_weight_stay_within_limits() {
        let font = |size, weight| FontOptions {
            size,
            weight,
            ..Default::default()
        };
        assert_eq!(font(0.0, 400.0).size_px(), 14.0);
        assert_eq!(font(2.0, 400.0).size_px(), 6.0);
        assert_eq!(font(500.0, 400.0).size_px(), 100.0);
        assert_eq!(font(14.0, 5000.0).weight_value(), 999.0);
    }

    #[test]
    fn families_end_with_the_defaults() {
        let families = |family: &str| {
            FontOptions {
                family: family.into(),
                ..Default::default()
            }
            .families()
        };
        assert_eq!(
            families("Consolas, 'Courier New', monospace"),
            ["Consolas", "Courier New"]
        );
        assert_eq!(
            families("\"Fira Code\", consolas"),
            ["Fira Code", "consolas", "Courier New"]
        );
        assert_eq!(families(""), ["Consolas", "Courier New"]);
    }

    #[test]
    fn line_numbers_go_by_the_cursor() {
        let numbers = |kind: LineNumbers| [8, 9, 10, 11, 12].map(|line| kind.at(line, 9, 12));
        assert_eq!(numbers(LineNumbers::Off), [None; 5]);
        assert_eq!(numbers(LineNumbers::On), [8, 9, 10, 11, 12].map(Some));
        assert_eq!(numbers(LineNumbers::Relative), [1, 9, 1, 2, 3].map(Some));
        let interval = [None, Some(9), Some(10), None, Some(12)];
        assert_eq!(numbers(LineNumbers::Interval), interval);
    }

    #[test]
    fn lines_wrap_at_the_view_or_the_column() {
        // 7 pixels per character, 14 for the scrollbar, 2 for the cursor: 100 columns.
        let width = 7.0 * 100.0 + 16.0;
        let column = |wrap: WordWrap, at| wrap.column(at, width, 14.0, 7.0);
        assert_eq!(column(WordWrap::Off, 80), None);
        assert_eq!(column(WordWrap::On, 80), Some(100));
        assert_eq!(column(WordWrap::WordWrapColumn, 120), Some(120));
        assert_eq!(column(WordWrap::Bounded, 80), Some(80));
        assert_eq!(column(WordWrap::Bounded, 120), Some(100));
        assert_eq!(WordWrap::On.column(80, 0.0, 14.0, 7.0), Some(1));
    }
}

/// `editor.wrappingStrategy`: count columns, or measure how wide chars are drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WrappingStrategy {
    #[default]
    Simple,
    Advanced,
}
