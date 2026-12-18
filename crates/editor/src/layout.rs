//! Where the line numbers and the text go. Follows `EditorLayoutInfoComputer.computeLayout` in
//! VS Code 1.150.0's `src/vs/editor/common/config/editorOptions.ts`, without the minimap.

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LayoutInput {
    pub width: f32,
    /// The line height, or 0 without a glyph margin.
    pub glyph_margin_width: f32,
    pub line_numbers: bool,
    pub line_count: usize,
    /// Room for at least this many digits, so text does not move in short files.
    pub min_digits: usize,
    /// The width of the widest digit.
    pub digit_width: f32,
    pub decorations_width: f32,
}

/// Left to right: glyph margin, line numbers, decorations, text. In pixels from the left edge.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EditorLayout {
    pub line_numbers_left: f32,
    pub line_numbers_width: f32,
    pub content_left: f32,
    pub content_width: f32,
}

impl EditorLayout {
    /// `lineDecorationsWidth` (10) and the folding controls (16), as by default.
    pub const DECORATIONS_WIDTH: f32 = 26.0;
    /// The width of the folding controls, at the right of the decorations.
    pub const FOLDING_WIDTH: f32 = 16.0;
    /// `lineNumbersMinChars`. 5 by default, but the workbench sets 3 for files
    /// (`src/vs/workbench/browser/parts/editor/textEditor.ts`).
    pub const MIN_DIGITS: usize = 3;

    /// `lineDecorationsWidth`, and 16 more for the folding controls when folding is on and
    /// `editor.showFoldingControls` is not `never`.
    pub fn decorations_width(folding_controls: bool) -> f32 {
        if folding_controls { 26.0 } else { 10.0 }
    }

    pub fn compute(input: LayoutInput) -> Self {
        let line_numbers_width = if input.line_numbers {
            let digits = input.line_count.max(1).ilog10() as usize + 1;
            (digits.max(input.min_digits) as f32 * input.digit_width).round()
        } else {
            0.0
        };
        let content_left = input.glyph_margin_width + line_numbers_width + input.decorations_width;
        Self {
            line_numbers_left: input.glyph_margin_width,
            line_numbers_width,
            content_left,
            content_width: (input.width - content_left).max(0.0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// VS Code's `editorLayoutProvider.test.ts`, "EditorLayoutProvider" 1, 2 and 5 to 8 (MIT,
    /// Copyright (c) Microsoft Corporation), for the values this layout has.
    #[test]
    fn matches_vs_code() {
        // Width, line numbers, lines, digit width; then numbers width, text left, text width.
        let cases = [
            (1000.0, false, 9, 10.0, 0.0, 10.0, 990.0),
            (900.0, false, 9, 10.0, 0.0, 10.0, 890.0),
            (900.0, true, 9, 10.0, 50.0, 60.0, 840.0),
            (900.0, true, 99_999, 10.0, 50.0, 60.0, 840.0),
            (900.0, true, 999_999, 10.0, 60.0, 70.0, 830.0),
            (900.0, true, 999_999, 5.0, 30.0, 40.0, 860.0),
            (900.0, true, 999_999, 5.05, 30.0, 40.0, 860.0),
        ];
        for (width, line_numbers, line_count, digit_width, numbers, left, text) in cases {
            let layout = EditorLayout::compute(LayoutInput {
                width,
                glyph_margin_width: 0.0,
                line_numbers,
                line_count,
                min_digits: 5,
                digit_width,
                decorations_width: 10.0,
            });
            assert_eq!(layout.line_numbers_width, numbers);
            assert_eq!(layout.content_left, left);
            assert_eq!(layout.content_width, text);
        }
    }

    #[test]
    fn the_glyph_margin_moves_the_rest_right() {
        let layout = EditorLayout::compute(LayoutInput {
            width: 852.0,
            glyph_margin_width: 19.0,
            line_numbers: true,
            line_count: 10_000,
            min_digits: EditorLayout::MIN_DIGITS,
            digit_width: 8.4,
            decorations_width: EditorLayout::DECORATIONS_WIDTH,
        });
        assert_eq!(layout.line_numbers_left, 19.0);
        assert_eq!(layout.content_left, 87.0);
        assert_eq!(layout.content_width, 765.0);
    }

    /// Measured in VS Code 1.150.0: a file of under 1,000 lines with 7.7 px digits starts its text at 68 px.
    #[test]
    fn a_short_file_has_room_for_three_digits() {
        let layout = EditorLayout::compute(LayoutInput {
            width: 852.0,
            glyph_margin_width: 19.0,
            line_numbers: true,
            line_count: 12,
            min_digits: EditorLayout::MIN_DIGITS,
            digit_width: 7.7,
            decorations_width: EditorLayout::DECORATIONS_WIDTH,
        });
        assert_eq!(layout.content_left, 68.0);
    }

    #[test]
    fn a_narrow_editor_has_no_negative_width() {
        let layout = EditorLayout::compute(LayoutInput {
            width: 20.0,
            glyph_margin_width: 19.0,
            line_numbers: true,
            line_count: 1,
            min_digits: EditorLayout::MIN_DIGITS,
            digit_width: 8.0,
            decorations_width: 26.0,
        });
        assert_eq!(layout.content_width, 0.0);
    }
}
