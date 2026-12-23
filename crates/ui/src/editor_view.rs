//! Draws a text buffer: only the lines in view, with line numbers. Follows VS Code 1.150.0's
//! `src/vs/editor/browser/viewParts/{viewLines,lineNumbers}` and
//! `src/vs/editor/common/viewLayout/viewLayout.ts`.

use std::rc::Rc;
use std::time::Duration;

use buffer::{Position, Range, Selection};
use editor::{
    Affinity, BracketGuides, Editor, EditorLayout, EditorOptions, GuideLine,
    HighlightActiveIndentation, LayoutInput, LineNumbers, MAX_LINE_CHARS, Scroll, ScrollSize,
    Scrollbar, ShowFoldingControls, ViewPosition, ViewRow, WrappingStrategy, display_offset_from,
    display_text_from, visible_lines, wheel_pixels, wheel_scroll,
};
use gpui::{
    App, Axis, BorderStyle, Bounds, ContentMask, Context, Corners, CursorStyle, DispatchPhase,
    Edges, ElementInputHandler, Entity, FocusHandle, Focusable, Hitbox, HitboxBehavior,
    IntoElement, KeyContext, ModifiersChangedEvent, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, PaintQuad, Pixels, Point, Render, ScrollDelta, ScrollEvent, ShapedLine,
    SharedString, Task, TextAlign, TextRun, Window, canvas, div, fill, point, prelude::*, px, quad,
    rgba, size,
};
use syntax::{Scope, Span};

use crate::active_theme::{self, Theme, TokenStyle};
use crate::editor_brackets;
use crate::editor_folding::{Chevron, FoldTarget, paint_chevron, shows_expanded};
use crate::editor_font::EditorFont;
use crate::editor_input::Composing;
use crate::editor_mouse::Selecting;
use crate::editor_shapes::{Strip, selection_quads};
use crate::editor_sticky::{Gutter, StickyFrame, StickyState, paint_sticky};
use crate::editor_syntax;
use crate::find_widget::{self, FindFields};
use crate::keymap::RunCommand;

pub const VERTICAL_SCROLLBAR_WIDTH: f64 = 14.0;
const HORIZONTAL_SCROLLBAR_HEIGHT: f64 = 12.0;
/// `editor.scrollBeyondLastColumn`.
const SCROLL_BEYOND_LAST_COLUMN: f64 = 4.0;
/// Dragging this far from the scrollbar puts the content back, as Windows scrollbars do.
const DRAG_RESET_DISTANCE: f64 = 140.0;
/// How long the cursor is visible, and how long it is not.
const BLINK_INTERVAL: Duration = Duration::from_millis(500);
/// `editor.cursorWidth` for a line.
const CURSOR_WIDTH: Pixels = px(2.0);
/// Space that stays visible beside the cursor when the text scrolls sideways to it.
const REVEAL_LEFT: f64 = 30.0;
const REVEAL_RIGHT: f64 = 15.0;

/// What scrolls into view after a command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reveal {
    Nothing,
    /// All cursors, if they fit.
    All,
    /// The same, without a line of space below.
    Minimal,
    /// The same, and never sideways.
    MinimalVertical,
    /// The selection nearest to the start or the end of the text.
    Top,
    Bottom,
    /// The first selection, the primary one.
    Primary,
    /// The selection that was added last.
    Last,
    /// The same, in the middle of the view if it was outside.
    LastInCenter,
}

/// A slider being dragged.
struct Drag {
    axis: Axis,
    scrollbar: Scrollbar,
    /// Where the mouse went down, and the scroll position then.
    pointer: Point<Pixels>,
    start: f64,
}

/// A scrollbar as drawn in one frame.
#[derive(Clone)]
struct Bar {
    axis: Axis,
    scrollbar: Scrollbar,
    track: Hitbox,
    slider: Hitbox,
}

/// `point` along an axis, and across it.
fn along(point: Point<Pixels>, axis: Axis) -> (f64, f64) {
    let (x, y) = (f64::from(point.x.as_f32()), f64::from(point.y.as_f32()));
    match axis {
        Axis::Horizontal => (x, y),
        Axis::Vertical => (y, x),
    }
}

pub struct EditorView {
    pub editor: Editor,
    /// Measured when first drawn.
    pub font: Option<EditorFont>,
    /// Where the text was last drawn, without the line numbers.
    pub text_area: Option<Bounds<Pixels>>,
    pub scroll: Scroll,
    /// The widest line drawn so far. Measuring every line of a large file would take too long.
    max_line_width: f64,
    /// The theme the text was last drawn in, so clicks find the text where it was drawn.
    theme: Option<Rc<Theme>>,
    drag: Option<Drag>,
    pub selecting: Option<Selecting>,
    /// Until it is done, clicks and commands do nothing: GPUI cannot tell an input method to stop,
    /// and it would insert its text again at the new place.
    pub composing: Option<Composing>,
    /// Scrolls when the text is drawn next: only then are its size and font known.
    reveal: Option<Reveal>,
    /// Go to Line: the line to highlight, and the one to bring into the middle of the view when
    /// the text is drawn next.
    pub(crate) preview_line: Option<usize>,
    pub(crate) center_line: Option<usize>,
    /// A line of a Markdown preview, to bring to the top when the text is drawn next.
    pub(crate) top_line: Option<f64>,
    /// A Search editor's matches, and the version of the text they are in: an edit leaves them.
    search_matches: Vec<buffer::Range>,
    search_matches_version: u64,
    /// Where to scroll after the lines wrapped again, to keep the line at the top.
    pub(crate) keep_top: Option<f64>,
    pub(crate) focus: FocusHandle,
    /// Whether keys go to this editor: it has the focus, and its window is the active one.
    focused: bool,
    /// The same, or its find widget has it: VS Code's `hasWidgetFocus`.
    widget_focused: bool,
    cursor_visible: bool,
    blink: Option<Task<()>>,
    /// The find and replace inputs.
    pub find_fields: FindFields,
    /// The selections before a find command, to see whether it moved them.
    pub find_selections: Option<Vec<Selection>>,
    /// The parse of the text that runs in the background.
    pub(crate) parsing: Option<Task<()>>,
    /// Finding the bracket pairs again, in the background.
    pub(crate) bracketing: Option<Task<()>>,
    /// Finding the foldable ranges again, after a moment, in the background.
    pub(crate) folding: Option<Task<()>>,
    /// The folding control or "⋯" the mouse went down on.
    pub(crate) fold_press: Option<FoldTarget>,
    /// The lines that stick at the top.
    pub(crate) sticky: StickyState,
}

/// Everything one frame paints.
struct Frame {
    line_height: Pixels,
    content: Bounds<Pixels>,
    lines: Vec<(Point<Pixels>, ShapedLine)>,
    numbers: Vec<(Point<Pixels>, ShapedLine)>,
    numbers_width: Pixels,
    current_lines: Vec<Bounds<Pixels>>,
    selections: Vec<(Bounds<Pixels>, Corners<Pixels>)>,
    cursors: Vec<Bounds<Pixels>>,
    /// Whole lines: the scope of Find in Selection, and the lines of the current match.
    find_lines: Vec<(Bounds<Pixels>, u32)>,
    /// The matches of the find widget, and the current one: background and border.
    find_matches: Vec<(Bounds<Pixels>, u32, u32)>,
    /// The line under text that an input method is composing.
    composing: Option<Bounds<Pixels>>,
    /// Indent guides, and whether each is the active one.
    guides: Vec<(Bounds<Pixels>, bool)>,
    /// Bracket pair guides, and their colors.
    bracket_guides: Vec<(Bounds<Pixels>, u32)>,
    /// The brackets at the cursors and their matches.
    bracket_boxes: Vec<Bounds<Pixels>>,
    /// Behind the first line of each folded range.
    fold_backgrounds: Vec<Bounds<Pixels>>,
    /// The "⋯" after it.
    fold_placeholders: Vec<(Point<Pixels>, ShapedLine)>,
    /// The chevrons in the gutter, and when those of unfolded ranges show.
    chevrons: Vec<Chevron>,
    controls: ShowFoldingControls,
    /// What clicks fold or unfold.
    fold_targets: Vec<FoldTarget>,
    editor: Hitbox,
    /// Line numbers and decorations: the chevrons show while the mouse is over them.
    margin: Hitbox,
    numbers_area: Hitbox,
    text: Hitbox,
    /// The lines that stick at the top, over the text.
    sticky: Option<Rc<StickyFrame>>,
    bars: Vec<Bar>,
}

impl EditorView {
    #[cfg(test)]
    pub fn new(buffer: buffer::TextBuffer, options: EditorOptions, cx: &mut Context<Self>) -> Self {
        Self::from_editor(Editor::new(buffer, options), cx)
    }

    /// A view of an editor made elsewhere, such as the twin of another view.
    /// `setMatchRanges`: a Search editor's matches, marked in the text as it is now.
    pub fn set_search_matches(&mut self, ranges: Vec<buffer::Range>) {
        self.search_matches = ranges;
        self.search_matches_version = self.editor.alternative_version();
    }

    /// The Search editor's matches that are marked.
    #[cfg(test)]
    pub fn search_matches_shown(&self) -> Vec<buffer::Range> {
        if self.editor.alternative_version() == self.search_matches_version {
            self.search_matches.clone()
        } else {
            Vec::new()
        }
    }

    pub fn from_editor(editor: Editor, cx: &mut Context<Self>) -> Self {
        Self {
            editor,
            font: None,
            text_area: None,
            scroll: Scroll::default(),
            max_line_width: 0.0,
            theme: None,
            drag: None,
            selecting: None,
            composing: None,
            reveal: None,
            preview_line: None,
            search_matches: Vec::new(),
            search_matches_version: 0,
            center_line: None,
            top_line: None,
            keep_top: None,
            focus: cx.focus_handle(),
            focused: false,
            widget_focused: false,
            cursor_visible: true,
            blink: None,
            find_fields: FindFields::new(cx),
            find_selections: None,
            parsing: None,
            bracketing: None,
            folding: None,
            fold_press: None,
            sticky: StickyState::new(cx.focus_handle()),
        }
    }

    /// Takes new settings. The font is measured when the text is drawn next.
    pub fn set_options(&mut self, options: EditorOptions, cx: &mut Context<Self>) {
        self.editor.set_options(options);
        self.font = None;
        self.max_line_width = 0.0;
        cx.notify();
    }

    fn prepaint(
        &mut self,
        bounds: Bounds<Pixels>,
        theme: &Rc<Theme>,
        window: &mut Window,
    ) -> Frame {
        self.theme = Some(theme.clone());
        let colors = theme.colors;
        let options = self.editor.options();
        let font = self
            .font
            .get_or_insert_with(|| EditorFont::resolve(&options.font, window))
            .clone();
        let decorations_width = EditorLayout::decorations_width(
            options.folding && options.show_folding_controls != ShowFoldingControls::Never,
        );
        let layout = EditorLayout::compute(LayoutInput {
            width: bounds.size.width.as_f32(),
            glyph_margin_width: font.line_height,
            line_numbers: options.line_numbers != LineNumbers::Off,
            line_count: self.editor.buffer().line_count(),
            min_digits: EditorLayout::MIN_DIGITS,
            digit_width: font.digit_width,
            decorations_width,
        });
        let (line_numbers, tab_size) = (options.line_numbers, options.tab_size);
        let folding_highlight = options.folding_highlight;
        let controls = if options.folding {
            options.show_folding_controls
        } else {
            ShowFoldingControls::Never
        };
        let content = Bounds::new(
            point(bounds.left() + px(layout.content_left), bounds.top()),
            size(px(layout.content_width), bounds.size.height),
        );
        self.text_area = Some(content);
        let view_height = f64::from(bounds.size.height.as_f32());
        let line_height = f64::from(font.line_height);
        self.wrap(&layout, &font, window);
        // Cheap: a clone shares the text.
        let buffer = self.editor.buffer().clone();
        let row_count = self.editor.view_row_count();
        self.editor
            .set_view_lines((view_height / line_height) as usize);
        self.resize(&layout, view_height, &font, row_count);
        if let Some(top) = self.keep_top.take() {
            self.scroll.scroll_to(self.scroll.left(), top);
        }
        if let Some(reveal) = self.reveal.take() {
            let width = self.reveal(reveal, window);
            self.max_line_width = self.max_line_width.max(width);
            self.resize(&layout, view_height, &font, row_count);
            self.scroll_to_reveal(reveal, window);
        }
        if let Some(line) = self.center_line.take() {
            self.scroll_to_center(line);
        }
        if let Some(line) = self.top_line.take() {
            self.scroll_line_to_top(line);
        }

        let text_left = content.left() - px(self.scroll.left() as f32);
        let numbers_left = bounds.left() + px(layout.line_numbers_left);
        let selections = self.editor.selections();
        let heads = self.editor.view_heads();
        let primary = selections[0].head.line;
        let only_cursors = selections.iter().all(|s| s.range().is_empty());
        // With wrapping at the edge of the view, all rows of the cursor's line are current.
        let whole_lines = self.editor.wrapping() && self.editor.word_wrap().at_viewport();
        let mut frame = Frame {
            line_height: px(font.line_height),
            content,
            lines: Vec::new(),
            numbers: Vec::new(),
            numbers_width: px(layout.line_numbers_width),
            current_lines: Vec::new(),
            selections: Vec::new(),
            cursors: Vec::new(),
            find_lines: Vec::new(),
            find_matches: Vec::new(),
            composing: None,
            guides: Vec::new(),
            bracket_guides: Vec::new(),
            bracket_boxes: Vec::new(),
            fold_backgrounds: Vec::new(),
            fold_placeholders: Vec::new(),
            chevrons: Vec::new(),
            controls,
            fold_targets: Vec::new(),
            // Order matters: later hitboxes lie on top.
            editor: window.insert_hitbox(bounds, HitboxBehavior::Normal),
            margin: window.insert_hitbox(
                Bounds::new(
                    bounds.origin,
                    size(px(layout.content_left), bounds.size.height),
                ),
                HitboxBehavior::Normal,
            ),
            numbers_area: window.insert_hitbox(
                Bounds::new(
                    point(numbers_left, bounds.top()),
                    size(px(layout.line_numbers_width), bounds.size.height),
                ),
                HitboxBehavior::Normal,
            ),
            text: window.insert_hitbox(content, HitboxBehavior::Normal),
            sticky: None,
            bars: Vec::new(),
        };
        let mut strips = vec![Vec::new(); selections.len()];
        let visible = visible_lines(&self.scroll, line_height, row_count);
        let lines_in_view = if visible.is_empty() {
            1..1
        } else {
            let first = self.editor.view_row(visible.start).line;
            first..self.editor.view_row(visible.end - 1).line + 1
        };
        // The matches change with the text; search again before they are drawn.
        self.editor.refresh_find();
        let colored = self.editor.shown_syntax_highlights(lines_in_view.clone());
        // A range from the row it starts in to the row it ends in.
        let to_rows = |range: &Range| {
            let start = self.editor.to_view(range.start, Affinity::Right);
            (
                start,
                self.editor.to_view(range.end, Affinity::Left).max(start),
            )
        };
        let selection_rows: Vec<_> = selections.iter().map(|s| to_rows(&s.range())).collect();
        let highlights = self.editor.find_highlights().unwrap_or_default();
        let in_view = |range: &&Range| {
            range.end.line >= lines_in_view.start && range.start.line < lines_in_view.end
        };
        let mut find_ranges: Vec<((ViewPosition, ViewPosition), u32, u32)> = highlights
            .matches
            .iter()
            .filter(in_view)
            .map(|range| (to_rows(range), colors.find_match_highlight, 0))
            .collect();
        if self.editor.alternative_version() == self.search_matches_version {
            find_ranges.extend(
                self.search_matches
                    .iter()
                    .filter(in_view)
                    .map(|range| (to_rows(range), colors.search_editor_find_match, 0)),
            );
        }
        find_ranges.extend(
            highlights
                .current
                .map(|range| (to_rows(&range), colors.find_match, colors.find_match_border)),
        );
        let mut find_lines: Vec<(Range, u32)> = highlights
            .scopes
            .iter()
            .filter(in_view)
            .map(|range| (*range, colors.find_range))
            .collect();
        find_lines.extend(
            highlights
                .range_highlight
                .map(|range| (range, colors.range_highlight)),
        );
        find_lines.extend(
            self.preview_line
                .map(|line| (Range::new(line, 1, line, 1), colors.range_highlight)),
        );
        let bracket_colors = self.bracket_colors(lines_in_view.clone(), &colors);
        let bracket_boxes: Vec<_> = self.bracket_boxes().iter().map(to_rows).collect();
        let options = self.editor.options();
        let bracket_guides = if options.bracket_pair_guides == BracketGuides::Off {
            Vec::new()
        } else {
            self.editor.row_bracket_guides(visible.clone())
        };
        let always_active =
            options.highlight_active_indentation == HighlightActiveIndentation::Always;
        let indent_size = self.editor.indent_size();
        let guides = self.editor.row_indent_guides(visible.clone());
        let active_guide = self.editor.active_indent_guide(lines_in_view.clone());
        let guide_width = px(font.char_width * self.editor.indent_size() as f32);
        // The chevrons, centered in the decorations, 2 px to the right as in `folding.css`.
        let chevron_size = font.size * 1.4;
        let chevron_x = content.left() - px(decorations_width) / 2.0 + px(1.0);
        let mut width = 0.0_f64;
        for (guides, row) in guides.into_iter().zip(visible.clone()) {
            let view_row = self.editor.view_row(row);
            let line = view_row.line;
            // Subtract as f64: both numbers can be too large for f32, the result is not.
            let y = bounds.top() + px(((row - 1) as f64 * line_height - self.scroll.top()) as f32);
            let number = line_numbers.at(line, primary, buffer.line_count());
            if let Some(number) = number.filter(|_| view_row.index == 0) {
                let color = if line == primary {
                    colors.line_number_active
                } else {
                    colors.line_number
                };
                let number = shape(number.to_string(), &font, color, window);
                let origin = window.pixel_snap_point(point(numbers_left, y));
                frame.numbers.push((origin, number));
            }
            // Without a font there is no row, but the font is there by now.
            let spans = colored
                .get(line.wrapping_sub(lines_in_view.start))
                .map_or(&[][..], Vec::as_slice);
            let brackets = bracket_colors
                .get(line.wrapping_sub(lines_in_view.start))
                .map_or(&[][..], Vec::as_slice);
            let Some((text, shaped)) =
                self.shape_row(&view_row, spans, brackets, Some(theme.as_ref()), window)
            else {
                continue;
            };
            width = width.max(f64::from(shaped.width().as_f32()));
            let origin = window.pixel_snap_point(point(text_left, y));
            let start = view_row.start_visible;
            let x = |column| {
                origin.x + shaped.x_for_index(display_offset_from(&text, tab_size, start, column))
            };
            // The line break counts as one character, after the last row of a line.
            let row_end = if view_row.end_column == buffer.line_max_column(line) {
                origin.x + shaped.width() + px(font.char_width)
            } else {
                origin.x + shaped.width()
            };
            let current_row = || {
                let row = point(content.left(), origin.y);
                Bounds::new(row, size(content.size.width, frame.line_height))
            };
            for (index, selection) in selections.iter().enumerate() {
                let current = if whole_lines {
                    selection.head.line == line
                } else {
                    heads[index].row == row
                };
                if only_cursors && current {
                    frame.current_lines.push(current_row());
                }
                if heads[index].row == row {
                    let cursor = cursor_bounds(x(heads[index].column), origin.y, content, &font);
                    frame.cursors.push(cursor);
                }
                let (start, end) = selection_rows[index];
                if selection.range().is_empty() || !(start.row..=end.row).contains(&row) {
                    continue;
                }
                let (starts_here, ends_here) = (row == start.row, row == end.row);
                if ends_here && end.column == 1 {
                    continue;
                }
                let left = if starts_here {
                    x(start.column)
                } else {
                    origin.x
                };
                let right = if ends_here { x(end.column) } else { row_end };
                let top = origin.y;
                strips[index].push(Strip { top, left, right });
            }
            for (range, color) in &find_lines {
                if (range.start.line..=range.end.line).contains(&line) {
                    frame.find_lines.push((current_row(), *color));
                }
            }
            for ((start, end), color, border) in &find_ranges {
                if !(start.row..=end.row).contains(&row) {
                    continue;
                }
                let left = if row == start.row {
                    x(start.column)
                } else {
                    origin.x
                };
                let right = if row == end.row {
                    x(end.column)
                } else {
                    row_end
                };
                // An empty match, such as one of `^`, shows as a thin line.
                let width = (right - left).max(px(2.0));
                let bounds = Bounds::new(point(left, origin.y), size(width, frame.line_height));
                frame.find_matches.push((bounds, *color, *border));
            }
            if let Some(Composing { before, after }) = self.composing
                && heads[0].row == row
            {
                let column = selections[0].head.column;
                let view_column = |column| view_row.view_column(column);
                let (left, right) = (
                    x(view_column(column.saturating_sub(before).max(1))),
                    x(view_column(column + after)),
                );
                let top = origin.y + frame.line_height - px(1.0);
                let underline = Bounds::new(point(left, top), size(right - left, px(1.0)));
                frame.composing = Some(underline);
            }
            let row_brackets = bracket_guides
                .get(row - visible.start)
                .map_or(&[][..], Vec::as_slice);
            for level in 1..=guides {
                if editor_brackets::under_bracket_guide(row_brackets, (level - 1) * indent_size + 1)
                {
                    continue;
                }
                let left = origin.x + guide_width * (level - 1) as f32;
                let guide = Bounds::new(point(left, origin.y), size(px(1.0), frame.line_height));
                let active = (always_active || row_brackets.is_empty())
                    && active_guide.is_some_and(|active| {
                        active.indent == level && (active.start..=active.end).contains(&line)
                    });
                frame.guides.push((guide, active));
            }
            // `leftOffset`: where the row's first column is.
            let first = x(view_row.view_column(view_row.start_column));
            for guide in row_brackets {
                let Some(color) = colors.bracket_guide(guide.level, guide.active) else {
                    continue;
                };
                let left = match guide.start {
                    GuideLine::Visible(column) => first + px(font.char_width) * (column - 1) as f32,
                    GuideLine::Column(column) => x(view_row.view_column(column)),
                };
                let end = guide.horizontal.map_or(left, |horizontal| {
                    x(view_row.view_column(horizontal.end_column))
                });
                let bounds =
                    editor_brackets::guide_bounds(guide, left, end, origin.y, frame.line_height);
                frame
                    .bracket_guides
                    .extend(bounds.map(|bounds| (bounds, color)));
            }
            for (start, end) in &bracket_boxes {
                if !(start.row..=end.row).contains(&row) {
                    continue;
                }
                let left = if row == start.row {
                    x(start.column)
                } else {
                    origin.x
                };
                let right = if row == end.row {
                    x(end.column)
                } else {
                    row_end
                };
                let bounds =
                    Bounds::new(point(left, origin.y), size(right - left, frame.line_height));
                frame.bracket_boxes.push(bounds);
            }
            // Without folding there are no ranges.
            let fold = self.editor.fold_range_at(line);
            if let Some(fold) = fold.filter(|_| view_row.index == 0) {
                let center = point(chevron_x, origin.y + frame.line_height / 2.0);
                if controls != ShowFoldingControls::Never {
                    frame.chevrons.push(Chevron {
                        center,
                        size: chevron_size,
                        collapsed: fold.collapsed,
                    });
                    // Only the chevron takes clicks, 10/16 of the icon wide.
                    let hit_width = chevron_size * 0.625;
                    frame.fold_targets.push(FoldTarget {
                        bounds: Bounds::new(
                            point(center.x - hit_width / 2.0, origin.y),
                            size(hit_width, frame.line_height),
                        ),
                        line,
                        icon: true,
                    });
                }
            }
            if fold.is_some_and(|fold| fold.collapsed) {
                if folding_highlight {
                    frame.fold_backgrounds.push(current_row());
                }
                if view_row.end_column == buffer.line_max_column(line) {
                    // `.inline-folded:after`: 0.2 em on either side.
                    let gap = font.size * 0.2;
                    let dots = shape("⋯".into(), &font, colors.fold_placeholder, window);
                    let left = origin.x + shaped.width() + gap;
                    let target = Bounds::new(
                        point(left - gap, origin.y),
                        size(dots.width() + gap * 2.0, frame.line_height),
                    );
                    frame.fold_targets.push(FoldTarget {
                        bounds: target,
                        line,
                        icon: false,
                    });
                    frame.fold_placeholders.push((point(left, origin.y), dots));
                    if self.editor.options().unfold_on_click_after_end_of_line {
                        let right = content.right().max(target.right());
                        frame.fold_targets.push(FoldTarget {
                            bounds: Bounds::new(
                                point(target.right(), origin.y),
                                size(right - target.right(), frame.line_height),
                            ),
                            line,
                            icon: false,
                        });
                    }
                }
            }
            if !shaped.text.is_empty() {
                frame.lines.push((origin, shaped));
            }
        }
        frame.current_lines.dedup();
        for strips in &strips {
            let slack = px(font.char_width / 4.0);
            let quads = selection_quads(strips, frame.line_height, slack);
            frame.selections.extend(quads);
        }
        // With the whole text in view, its width is known again.
        self.max_line_width = if visible == (1..row_count + 1) {
            width
        } else {
            self.max_line_width.max(width)
        };
        // Again, now that the width of these lines is known.
        self.resize(&layout, view_height, &font, row_count);
        let gutter = Gutter {
            numbers_left,
            numbers_width: frame.numbers_width,
            chevron_x,
            chevron_size,
            controls,
        };
        frame.sticky = self
            .prepaint_sticky(bounds, content, &gutter, theme, window)
            .map(Rc::new);
        self.sticky.frame = frame.sticky.clone();
        frame.bars = self.bars(content, window);
        frame
    }

    /// Wraps the lines for the width of the view, as `editor.wordWrap` says. The line at the top
    /// stays there.
    fn wrap(&mut self, layout: &EditorLayout, font: &EditorFont, window: &Window) {
        let char_width = f64::from(font.char_width);
        let column = self.editor.word_wrap().column(
            self.editor.options().word_wrap_column,
            f64::from(layout.content_width),
            VERTICAL_SCROLLBAR_WIDTH,
            char_width,
        );
        let full_width = f64::from(font.full_width_char_width) / char_width;
        let widths = (self.editor.options().wrapping_strategy == WrappingStrategy::Advanced)
            .then(|| font.char_widths(window));
        let options = column.map(|column| self.editor.wrap_options(column, full_width, widths));
        let line_height = f64::from(font.line_height);
        let top_row = (self.scroll.top() / line_height) as usize + 1;
        let top = self.editor.to_model(ViewPosition {
            row: top_row,
            column: 1,
        });
        let below_top = self.scroll.top() - (top_row - 1) as f64 * line_height;
        if self.editor.set_wrap(options) {
            self.max_line_width = 0.0;
            let row = self.editor.to_view(top, Affinity::Right).row;
            self.keep_top = Some((row - 1) as f64 * line_height + below_top);
        }
    }

    /// A row as it is drawn, and the part of its text that is: the indentation of a wrapped row
    /// as spaces, and the part of the line in the row. `spans` style the line in `theme`: a bold or
    /// italic face can move what follows.
    pub fn shape_row(
        &self,
        row: &ViewRow,
        spans: &[Span],
        brackets: &[(std::ops::Range<usize>, u32)],
        theme: Option<&Theme>,
        window: &Window,
    ) -> Option<(String, ShapedLine)> {
        let font = self.font.as_ref()?;
        // One more than is drawn, so the cut shows.
        let text = self.editor.view_row_text(row, MAX_LINE_CHARS + 1);
        let tab_size = self.editor.options().tab_size;
        let display = display_text_from(&text, tab_size, row.start_visible);
        let language = self.editor.language();
        let style = |scope: Option<Scope>| match (theme, language, scope) {
            (Some(theme), Some(language), Some(scope)) => theme.style(language, scope),
            (Some(theme), language, _) => theme.plain(language),
            // Not drawn yet.
            (None, ..) => TokenStyle::default(),
        };
        let runs = editor_syntax::runs(row, &text, display.len(), spans, tab_size, font, &style);
        let runs = editor_syntax::recolor(runs, row, &text, display.len(), tab_size, brackets);
        let shaped = shape_runs(display, font, &runs, window);
        Some((text, shaped))
    }

    /// A row as it was drawn: a bold or italic face can be wider than the regular one.
    pub fn shape_drawn_row(&self, row: &ViewRow, window: &Window) -> Option<(String, ShapedLine)> {
        let spans = self.editor.syntax_highlights(row.line..row.line + 1);
        self.shape_row(row, &spans[0], &[], self.theme.as_deref(), window)
    }

    /// The brackets to box: those at the cursors and their matches, while the editor or its find
    /// widget has the focus. None on a line a fold hides, as VS Code draws no decoration there.
    pub(crate) fn bracket_boxes(&self) -> Vec<Range> {
        if !self.widget_focused {
            return Vec::new();
        }
        self.editor
            .matching_brackets()
            .into_iter()
            .flat_map(|(open, close)| [open, close])
            .filter(|bracket| !self.editor.is_hidden(bracket.start.line))
            .collect()
    }

    /// How far a place in the rows is from the start of its row, and the width of that row.
    fn x_at(&self, at: ViewPosition, window: &Window) -> (f64, f64) {
        let row = self.editor.view_row(at.row);
        let Some((text, shaped)) = self.shape_drawn_row(&row, window) else {
            return (0.0, 0.0);
        };
        let tab_size = self.editor.options().tab_size;
        let offset = display_offset_from(&text, tab_size, row.start_visible, at.column);
        let x = shaped.x_for_index(offset);
        (f64::from(x.as_f32()), f64::from(shaped.width().as_f32()))
    }

    /// The top left corner of a place in the window, and the line height.
    pub fn point_at(&self, at: Position, window: &Window) -> Option<(Point<Pixels>, Pixels)> {
        let (area, font) = (self.text_area?, self.font.as_ref()?);
        // The primary cursor can show at the end of the row before.
        let at = if at == self.editor.primary().head {
            self.editor.view_heads()[0]
        } else {
            self.editor.to_view(at, Affinity::Right)
        };
        let x = self.x_at(at, window).0 - self.scroll.left();
        let y = (at.row - 1) as f64 * f64::from(font.line_height) - self.scroll.top();
        let origin = area.origin + point(px(x as f32), px(y as f32));
        Some((origin, px(font.line_height)))
    }

    /// Whether keys go to the text of this editor.
    pub fn focused(&self) -> bool {
        self.focused
    }

    /// Draws again after a command, with the cursor visible.
    pub fn changed(&mut self, reveal: Reveal, cx: &mut Context<Self>) {
        self.composing = None;
        self.reveal = Some(reveal);
        self.restart_blink(cx);
        cx.notify();
    }

    /// What is true for the when-clauses of keybindings, as in VS Code's `editorContextKeys.ts`.
    /// The editor has the focus also when its find widget has it; its text only when it has.
    fn key_context(&self, window: &Window) -> KeyContext {
        let mut context = KeyContext::default();
        context.add("editorFocus");
        // A sticky line is no input.
        if self.sticky.focused {
            context.add("stickyScrollFocused");
        } else {
            context.add("inputFocus");
            context.add("textInputFocus");
        }
        if self.sticky_visible() {
            context.add("stickyScrollVisible");
        }
        if self.focus.is_focused(window) {
            context.add("editorTextFocus");
        }
        if self.editor.find_state().is_revealed {
            context.add("findWidgetVisible");
        }
        if self.editor.options().folding {
            context.add("foldingEnabled");
        }
        let selections = self.editor.selections();
        if selections.len() > 1 {
            context.add("editorHasMultipleSelections");
        }
        if selections.iter().any(|s| !s.range().is_empty()) {
            context.add("editorHasSelection");
        }
        context
    }

    fn restart_blink(&mut self, cx: &mut Context<Self>) {
        self.cursor_visible = true;
        self.blink = self.focused.then(|| {
            cx.spawn(async move |view, cx| {
                loop {
                    cx.background_executor().timer(BLINK_INTERVAL).await;
                    let blink = view.update(cx, |view, cx| {
                        view.cursor_visible = !view.cursor_visible;
                        cx.notify();
                    });
                    if blink.is_err() {
                        break;
                    }
                }
            })
        });
    }

    /// The places that must come into view, in rows: from the first to the last.
    fn revealed(&self, reveal: Reveal) -> Option<(ViewPosition, ViewPosition)> {
        let selections = self.editor.selections();
        let ends = |selection: &Selection| {
            let range = selection.range();
            let start = self.editor.to_view(range.start, Affinity::Right);
            (
                start,
                self.editor.to_view(range.end, Affinity::Left).max(start),
            )
        };
        match reveal {
            Reveal::Nothing => None,
            Reveal::All | Reveal::Minimal | Reveal::MinimalVertical if selections.len() == 1 => {
                let head = self.editor.view_heads()[0];
                Some((head, head))
            }
            Reveal::All | Reveal::Minimal | Reveal::MinimalVertical => {
                let all: Vec<_> = selections.iter().map(ends).collect();
                let first = all.iter().map(|(start, _)| *start).min();
                first.zip(all.iter().map(|(_, end)| *end).max())
            }
            Reveal::Top => selections.iter().map(ends).min(),
            Reveal::Bottom => selections.iter().map(ends).max(),
            Reveal::Primary => selections.first().map(ends),
            Reveal::Last | Reveal::LastInCenter => selections.last().map(ends),
        }
    }

    /// The width of the row that must come into view, so that there is room to scroll there.
    fn reveal(&self, reveal: Reveal, window: &Window) -> f64 {
        let last = self.revealed(reveal).map(|(_, last)| last);
        last.map_or(0.0, |last| self.x_at(last, window).1)
    }

    /// Whether lines wrap at the edge of the view, so that nothing scrolls sideways.
    fn wraps_at_viewport(&self) -> bool {
        self.editor.wrapping() && self.editor.word_wrap().at_viewport()
    }

    /// Scrolls as little as needed. Follows `_computeScrollTopToRevealRange` and
    /// `_computeScrollLeftToReveal` in VS Code's `viewLines.ts`.
    fn scroll_to_reveal(&mut self, reveal: Reveal, window: &Window) {
        let Some((first, last)) = self.revealed(reveal) else {
            return;
        };
        let Some(font) = &self.font else { return };
        let (line_height, size) = (f64::from(font.line_height), self.scroll.size());
        // Room for the sticky lines above, as many lines less one below, and one line more so
        // that the cursor does not stick to the bottom edge. The mouse reveals no more than it
        // must.
        let minimal = matches!(reveal, Reveal::Minimal | Reveal::MinimalVertical);
        let sticky = &self.editor.options().sticky_scroll;
        let context = if minimal || !sticky.enabled {
            0.0
        } else {
            (size.view_height / line_height / 2.0).min(sticky.max_line_count as f64)
        };
        let below = if minimal { 0.0 } else { 1.0 };
        let start = (first.row - 1) as f64 * line_height - context * line_height;
        let end = last.row as f64 * line_height + ((context - 1.0).max(0.0) + below) * line_height;
        let (mut left, mut top) = (self.scroll.left(), self.scroll.top());
        let in_view = start >= top && end <= top + size.view_height;
        if reveal == Reveal::LastInCenter && !in_view {
            top = (start + end - size.view_height) / 2.0;
        } else if first == last || end - start <= size.view_height {
            top = editor::reveal(top, size.view_height, start..end);
        }
        let sideways = reveal != Reveal::MinimalVertical && !self.wraps_at_viewport();
        if first.row == last.row && sideways {
            let view = size.view_width - VERTICAL_SCROLLBAR_WIDTH;
            let start = (self.x_at(first, window).0 - REVEAL_LEFT).max(0.0);
            let end = self.x_at(last, window).0 + REVEAL_RIGHT;
            left = editor::reveal(left, view, start..end);
        }
        self.scroll.scroll_to(left, top);
    }

    /// Scrolls by pixels. Returns whether anything moved.
    pub fn scroll_by(&mut self, dx: f64, dy: f64, cx: &mut Context<Self>) -> bool {
        let moved = self.scroll.scroll_by(dx, dy);
        if moved {
            cx.notify();
        }
        moved
    }

    /// Scrolls down this many lines, or up, and leaves the cursors.
    pub fn scroll_lines(&mut self, lines: isize, cx: &mut Context<Self>) {
        if let Some(font) = &self.font {
            let pixels = lines as f64 * f64::from(font.line_height);
            self.scroll_by(0.0, pixels, cx);
        }
    }

    fn position(&self, axis: Axis) -> f64 {
        match axis {
            Axis::Horizontal => self.scroll.left(),
            Axis::Vertical => self.scroll.top(),
        }
    }

    fn set_position(&mut self, axis: Axis, position: f64, cx: &mut Context<Self>) {
        let moved = match axis {
            Axis::Horizontal => self.scroll.scroll_to(position, self.scroll.top()),
            Axis::Vertical => self.scroll.scroll_to(self.scroll.left(), position),
        };
        if moved {
            cx.notify();
        }
    }

    /// The mouse went down on a scrollbar. Outside the slider, the content jumps there first.
    fn start_drag(&mut self, bar: &Bar, pointer: Point<Pixels>, cx: &mut Context<Self>) {
        if !bar.slider.bounds.contains(&pointer) {
            let offset = along(pointer, bar.axis).0 - along(bar.track.bounds.origin, bar.axis).0;
            self.set_position(bar.axis, bar.scrollbar.position_for_click(offset), cx);
        }
        self.drag = Some(Drag {
            axis: bar.axis,
            scrollbar: bar.scrollbar,
            pointer,
            start: self.position(bar.axis),
        });
        cx.notify();
    }

    fn drag_to(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        let Some(drag) = &self.drag else { return };
        if !event.dragging() {
            return self.end_drag(cx);
        }
        let (from, from_across) = along(drag.pointer, drag.axis);
        let (to, to_across) = along(event.position, drag.axis);
        let distance = if (to_across - from_across).abs() > DRAG_RESET_DISTANCE {
            0.0
        } else {
            drag.scrollbar.distance_for_drag(to - from)
        };
        let (axis, position) = (drag.axis, drag.start + distance);
        self.set_position(axis, position, cx);
    }

    fn end_drag(&mut self, cx: &mut Context<Self>) {
        if self.drag.take().is_some() {
            cx.notify();
        }
    }

    /// The scrollbars that are needed, over the right and bottom edges of the text.
    fn bars(&self, content: Bounds<Pixels>, window: &mut Window) -> Vec<Bar> {
        let size_px = self.scroll.size();
        let vertical = Scrollbar::new(
            size_px.view_height,
            size_px.content_height,
            self.scroll.top(),
            0.0,
        );
        let horizontal = Scrollbar::new(
            size_px.view_width,
            size_px.content_width,
            self.scroll.left(),
            VERTICAL_SCROLLBAR_WIDTH,
        );
        let mut bars = Vec::new();
        if let Some(scrollbar) = vertical {
            let width = px(VERTICAL_SCROLLBAR_WIDTH as f32);
            let left = content.right() - width;
            let track = Bounds::new(point(left, content.top()), size(width, content.size.height));
            let slider = Bounds::new(
                point(left, content.top() + px(scrollbar.slider_position() as f32)),
                size(width, px(scrollbar.slider_size() as f32)),
            );
            bars.push(Bar {
                axis: Axis::Vertical,
                scrollbar,
                track: window.insert_hitbox(track, HitboxBehavior::Normal),
                slider: window.insert_hitbox(slider, HitboxBehavior::Normal),
            });
        }
        if let Some(scrollbar) = horizontal {
            let height = px(HORIZONTAL_SCROLLBAR_HEIGHT as f32);
            let top = content.bottom() - height;
            let width = content.size.width - px(VERTICAL_SCROLLBAR_WIDTH as f32);
            let track = Bounds::new(point(content.left(), top), size(width, height));
            let slider = Bounds::new(
                point(content.left() + px(scrollbar.slider_position() as f32), top),
                size(px(scrollbar.slider_size() as f32), height),
            );
            bars.push(Bar {
                axis: Axis::Horizontal,
                scrollbar,
                track: window.insert_hitbox(track, HitboxBehavior::Normal),
                slider: window.insert_hitbox(slider, HitboxBehavior::Normal),
            });
        }
        bars
    }

    fn resize(
        &mut self,
        layout: &EditorLayout,
        view_height: f64,
        font: &EditorFont,
        row_count: usize,
    ) {
        let line_height = f64::from(font.line_height);
        let view_width = f64::from(layout.content_width);
        // `_computeContentWidth` in VS Code's `viewLayout.ts`.
        let content_width = if self.wraps_at_viewport() {
            self.max_line_width
        } else {
            self.max_line_width
                + SCROLL_BEYOND_LAST_COLUMN * f64::from(font.char_width)
                + VERTICAL_SCROLLBAR_WIDTH
        };
        let below_last_line = if self.editor.options().scroll_beyond_last_line {
            (view_height - line_height).max(0.0)
        } else if content_width > view_width {
            HORIZONTAL_SCROLLBAR_HEIGHT
        } else {
            0.0
        };
        self.scroll.set_size(ScrollSize {
            view_width,
            view_height,
            content_width,
            content_height: row_count as f64 * line_height + below_last_line,
        });
    }
}

/// The cursor before a character. It starts one pixel early where there is room, as in VS Code.
fn cursor_bounds(
    x: Pixels,
    top: Pixels,
    content: Bounds<Pixels>,
    font: &EditorFont,
) -> Bounds<Pixels> {
    let x = if x > content.left() { x - px(1.0) } else { x };
    Bounds::new(
        point(x.round(), top),
        size(CURSOR_WIDTH, px(font.line_height)),
    )
}

/// GPUI keeps the result for the next frame, so a line that stays in view is shaped once.
pub(crate) fn shape(text: String, font: &EditorFont, color: u32, window: &Window) -> ShapedLine {
    let run = font.run(text.len(), color);
    shape_runs(text, font, &[run], window)
}

fn shape_runs(text: String, font: &EditorFont, runs: &[TextRun], window: &Window) -> ShapedLine {
    window
        .text_system()
        .shape_line(SharedString::from(text), font.size, runs, None)
}

fn paint(
    view: &Entity<EditorView>,
    bounds: Bounds<Pixels>,
    frame: Frame,
    window: &mut Window,
    cx: &mut App,
) {
    let EditorView {
        focused,
        cursor_visible,
        ref focus,
        ..
    } = *view.read(cx);
    let focus = focus.clone();
    let colors = active_theme::colors(cx);
    // Painting a line only fails when a glyph cannot be drawn; the rest is still worth showing.
    window.with_content_mask(Some(ContentMask { bounds }), |window| {
        let expanded = shows_expanded(
            frame.controls,
            window.is_window_hovered() && frame.margin.is_hovered(window),
        );
        for chevron in &frame.chevrons {
            if chevron.collapsed || expanded {
                paint_chevron(chevron, colors.folding_control, window);
            }
        }
        for (origin, number) in &frame.numbers {
            let width = Some(frame.numbers_width);
            let _ = number.paint(
                *origin,
                frame.line_height,
                TextAlign::Right,
                width,
                window,
                cx,
            );
        }
    });
    window.with_content_mask(
        Some(ContentMask {
            bounds: frame.content,
        }),
        |window| {
            for line in &frame.current_lines {
                window.paint_quad(bordered(
                    *line,
                    colors.current_line,
                    colors.current_line_border,
                    2.0,
                ));
            }
            for bounds in &frame.fold_backgrounds {
                window.paint_quad(fill(*bounds, rgba(colors.fold_background)));
            }
            for (bounds, color) in &frame.find_lines {
                window.paint_quad(fill(*bounds, rgba(*color)));
            }
            for (bounds, color, border) in &frame.find_matches {
                window.paint_quad(bordered(*bounds, *color, *border, 2.0));
            }
            let color = if focused {
                colors.selection
            } else {
                colors.selection_inactive
            };
            for (bounds, corners) in &frame.selections {
                window.paint_quad(fill(*bounds, rgba(color)).corner_radii(*corners));
            }
            for (bounds, active) in &frame.guides {
                let color = if *active {
                    colors.indent_guide_active
                } else {
                    colors.indent_guide
                };
                window.paint_quad(fill(window.pixel_snap_bounds(*bounds), rgba(color)));
            }
            for (bounds, color) in &frame.bracket_guides {
                window.paint_quad(fill(window.pixel_snap_bounds(*bounds), rgba(*color)));
            }
            for bounds in &frame.bracket_boxes {
                let (background, border) = (colors.bracket_match, colors.bracket_match_border);
                window.paint_quad(bordered(*bounds, background, border, 1.0));
            }
            for (origin, line) in &frame.lines {
                let _ = line.paint(
                    *origin,
                    frame.line_height,
                    TextAlign::Left,
                    None,
                    window,
                    cx,
                );
            }
            for (origin, dots) in &frame.fold_placeholders {
                let _ = dots.paint(
                    *origin,
                    frame.line_height,
                    TextAlign::Left,
                    None,
                    window,
                    cx,
                );
            }
            if let Some(underline) = frame.composing {
                window.paint_quad(fill(underline, rgba(colors.editor_fg)));
            }
            if focused && cursor_visible {
                for cursor in &frame.cursors {
                    window.paint_quad(fill(*cursor, rgba(colors.cursor)));
                }
            }
        },
    );
    if let Some(sticky) = &frame.sticky {
        paint_sticky(sticky, &colors, window, cx);
    }
    window.handle_input(&focus, ElementInputHandler::new(bounds, view.clone()), cx);
    paint_scrollbars(view, &frame, window, cx);
    handle_mouse(view, frame, window);
}

/// A quad with a background and a border inside its bounds, either of which can be none (0).
fn bordered(bounds: Bounds<Pixels>, background: u32, border: u32, width: f32) -> PaintQuad {
    let width = if border == 0 { 0.0 } else { width };
    quad(
        bounds,
        Corners::default(),
        rgba(background),
        Edges::all(px(width)),
        rgba(border),
        BorderStyle::Solid,
    )
}

fn paint_scrollbars(view: &Entity<EditorView>, frame: &Frame, window: &mut Window, cx: &App) {
    window.set_cursor_style(CursorStyle::IBeam, &frame.text);
    let dragged = view.read(cx).drag.as_ref().map(|drag| drag.axis);
    let mouse_over = window.is_window_hovered() && frame.editor.is_hovered(window);
    let colors = active_theme::colors(cx);
    for bar in &frame.bars {
        window.set_cursor_style(CursorStyle::Arrow, &bar.track);
        let color = if dragged == Some(bar.axis) {
            colors.scrollbar_slider_active
        } else if !mouse_over {
            continue;
        } else if bar.slider.is_hovered(window) {
            colors.scrollbar_slider_hover
        } else {
            colors.scrollbar_slider
        };
        window.paint_quad(fill(bar.slider.bounds, rgba(color)));
    }
}

fn handle_mouse(view: &Entity<EditorView>, frame: Frame, window: &mut Window) {
    let Frame {
        editor,
        bars,
        text,
        numbers_area,
        margin,
        fold_targets,
        sticky,
        ..
    } = frame;
    let fold_targets = Rc::new(fold_targets);
    if let Some(sticky) = sticky {
        handle_sticky_mouse(view, sticky, window);
    }

    let (target, area) = (view.clone(), editor.clone());
    window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
        if phase != DispatchPhase::Bubble || !area.should_handle_scroll(window) {
            return;
        }
        target.update(cx, |view, cx| {
            let size = view.scroll.size();
            let (dx, dy) = match event.delta {
                ScrollDelta::Pixels(delta) => {
                    (f64::from(delta.x.as_f32()), f64::from(delta.y.as_f32()))
                }
                ScrollDelta::Lines(delta) => (
                    wheel_pixels(f64::from(delta.x), size.view_width),
                    wheel_pixels(f64::from(delta.y), size.view_height),
                ),
            };
            let (dx, dy) = wheel_scroll(dx, dy, event.modifiers.alt);
            view.scroll_by(dx, dy, cx);
        });
        cx.stop_propagation();
    });

    let (target, pressable) = (view.clone(), bars.clone());
    let down_targets = fold_targets.clone();
    // A fold target counts only where this editor is under the mouse, not something over it.
    let (gutter, gutter_up, text_up) = (margin.clone(), margin.clone(), text.clone());
    window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
        let left = event.button == MouseButton::Left;
        if phase != DispatchPhase::Bubble || !(left || event.button == MouseButton::Middle) {
            return;
        }
        let bar = pressable.iter().find(|bar| bar.track.is_hovered(window));
        let on_numbers = numbers_area.is_hovered(window);
        let targets = down_targets.clone();
        target.update(cx, |view, cx| match bar {
            Some(bar) if left => view.start_drag(bar, event.position, cx),
            Some(_) => {}
            // A chevron takes the click; the "⋯" is text too.
            None if (gutter.is_hovered(window) || text.is_hovered(window))
                && view.press_fold(&targets, event.position) => {}
            None if on_numbers || text.is_hovered(window) => {
                view.press(event, on_numbers, window, cx);
            }
            None => {}
        });
    });

    let target = view.clone();
    // Redraw only when the mouse enters or leaves something that looks different for it.
    let watched: Vec<Hitbox> = [editor, margin]
        .into_iter()
        .chain(bars.into_iter().map(|bar| bar.slider))
        .collect();
    let before: Vec<bool> = watched
        .iter()
        .map(|hitbox| hitbox.is_hovered(window))
        .collect();
    window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
        if phase != DispatchPhase::Bubble {
            return;
        }
        target.update(cx, |view, cx| {
            view.drag_to(event, cx);
            view.select_to(event, window, cx);
        });
        let changed = watched
            .iter()
            .zip(&before)
            .any(|(hitbox, before)| hitbox.is_hovered(window) != *before);
        if changed {
            cx.notify(target.entity_id());
        }
    });

    let target = view.clone();
    window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
        if phase == DispatchPhase::Bubble {
            let over = gutter_up.is_hovered(window) || text_up.is_hovered(window);
            target.update(cx, |view, cx| {
                if over {
                    view.release_fold(
                        &fold_targets,
                        event.position,
                        event.button,
                        event.modifiers,
                        cx,
                    );
                } else {
                    view.fold_press = None;
                }
                view.release(event.button);
                if event.button == MouseButton::Left {
                    view.end_drag(cx);
                }
            });
        }
    });
}

/// Clicks on the sticky lines, and Shift over them.
fn handle_sticky_mouse(view: &Entity<EditorView>, sticky: Rc<StickyFrame>, window: &mut Window) {
    let (target, frame) = (view.clone(), sticky.clone());
    window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
        if phase != DispatchPhase::Bubble || event.button != MouseButton::Left {
            return;
        }
        let pressed = frame.target_at(event.position, window);
        if pressed.is_some() {
            target.update(cx, |view, _| view.sticky.press = pressed);
        }
    });

    let (target, frame) = (view.clone(), sticky.clone());
    window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
        if phase != DispatchPhase::Bubble || event.button != MouseButton::Left {
            return;
        }
        let released = frame.target_at(event.position, window);
        target.update(cx, |view, cx| {
            let pressed = view.sticky.press.take();
            if let Some(released) = released.filter(|released| pressed == Some(*released)) {
                view.click_sticky(
                    &frame,
                    released,
                    event.position,
                    event.modifiers,
                    window,
                    cx,
                );
            }
        });
    });

    let (target, frame) = (view.clone(), sticky.clone());
    let before = sticky.target_at(window.mouse_position(), window);
    let gutter_before = sticky.gutter.is_hovered(window);
    window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
        if phase != DispatchPhase::Bubble {
            return;
        }
        let now = frame.target_at(event.position, window);
        if event.modifiers.shift
            && let Some(now) = now
        {
            target.update(cx, |view, cx| view.show_sticky_end(Some(now.index), cx));
        }
        // The hovered line has another background, and the chevrons show over the gutter.
        if now != before || frame.gutter.is_hovered(window) != gutter_before {
            cx.notify(target.entity_id());
        }
    });
}

impl Focusable for EditorView {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for EditorView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // GPUI draws the window again when either of these changes.
        let focused = self.focus.is_focused(window) && window.is_window_active();
        if focused != self.focused {
            self.focused = focused;
            // The release of the mouse button can go to another window.
            self.selecting = None;
            self.restart_blink(cx);
        }
        self.widget_focused = self.focus.contains_focused(window, cx) && window.is_window_active();
        self.check_sticky_focus(window);
        self.parse(cx);
        self.find_brackets(cx);
        self.find_folds(cx);
        self.find_sticky(cx);
        let (view, painted): (Entity<Self>, Entity<Self>) = (cx.entity(), cx.entity());
        div()
            .debug_selector(|| "editor".into())
            .key_context(self.key_context(window))
            // This also takes the focus when the mouse goes down here.
            .track_focus(&self.focus)
            .on_key_down(find_widget::on_key_down(cx))
            .on_modifiers_changed(
                cx.listener(|view, event: &ModifiersChangedEvent, window, cx| {
                    view.sticky_modifiers(event.modifiers, window, cx);
                }),
            )
            .on_action(cx.listener(|view, command: &RunCommand, window, cx| {
                if !view.run(&command.id, &command.args, window, cx) {
                    // Perhaps one for the window.
                    cx.propagate();
                }
            }))
            .size_full()
            .child(
                canvas(
                    move |bounds, window, cx| {
                        let theme = active_theme::active(cx);
                        view.update(cx, |view, _| view.prepaint(bounds, &theme, window))
                    },
                    move |bounds, frame, window, cx| paint(&painted, bounds, frame, window, cx),
                )
                .size_full(),
            )
            .children(find_widget::find_widget(self, window, cx))
            // What has the keyboard while a sticky line has it.
            .child(div().track_focus(&self.sticky.focus))
    }
}

#[cfg(test)]
pub mod tests {
    use buffer::Eol;
    use gpui::{
        Modifiers, MouseButton, ScrollDelta, ScrollEvent, TestAppContext, VisualTestContext, size,
    };

    use buffer::TextBuffer;

    use super::*;

    /// An editor of 852 x 477 px with the focus. GPUI's test font is 0.6 em wide, so 8.4 px at
    /// 14 px.
    pub fn open<'a>(
        text: &str,
        cx: &'a mut TestAppContext,
    ) -> (Entity<EditorView>, &'a mut VisualTestContext) {
        let buffer = TextBuffer::new(text, Eol::Lf);
        cx.update(crate::keymap::install);
        let (view, cx) = cx.add_window_view(|window, cx| {
            let view = EditorView::new(buffer, EditorOptions::default(), cx);
            window.focus(&view.focus, cx);
            window.activate_window();
            view
        });
        cx.simulate_resize(size(px(852.0), px(477.0)));
        cx.run_until_parked();
        (view, cx)
    }

    fn ten_thousand_lines() -> String {
        let lines: Vec<String> = (1..=10_000).map(|n| format!("line {n}")).collect();
        lines.join("\n")
    }

    fn scroll(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> Scroll {
        cx.update(|_, cx| view.read(cx).scroll)
    }

    #[gpui::test]
    fn content_is_as_high_as_its_lines(cx: &mut TestAppContext) {
        let (view, cx) = open(&ten_thousand_lines(), cx);
        let size = scroll(&view, cx).size();
        assert_eq!(size.view_height, 477.0);
        // 852 - glyph margin 19 - numbers 5 x 8.4 = 42 - decorations 26.
        assert_eq!(size.view_width, 765.0);
        // The last line can scroll up to the top.
        assert_eq!(size.content_height, 10_000.0 * 19.0 + 477.0 - 19.0);
    }

    #[gpui::test]
    fn content_is_as_wide_as_the_widest_line_seen(cx: &mut TestAppContext) {
        let (view, cx) = open(&"x".repeat(200), cx);
        let width = scroll(&view, cx).size().content_width;
        // 200 characters, 4 more, and the vertical scrollbar.
        assert!((width - (204.0 * 8.4 + 14.0)).abs() < 0.1, "{width}");
    }

    #[gpui::test]
    fn an_empty_file_opens(cx: &mut TestAppContext) {
        let (view, cx) = open("", cx);
        assert_eq!(scroll(&view, cx).size().content_height, 477.0);
    }

    fn wheel(cx: &mut VisualTestContext, x: f32, y: f32, modifiers: Modifiers) {
        cx.simulate_event(ScrollEvent {
            position: point(px(400.0), px(200.0)),
            delta: ScrollDelta::Lines(point(x, y)),
            modifiers,
            ..Default::default()
        });
    }

    fn close_to(actual: f64, expected: f64) {
        assert!(
            (actual - expected).abs() < 1.0,
            "{actual}, expected {expected}"
        );
    }

    #[gpui::test]
    fn one_wheel_notch_scrolls_50_pixels(cx: &mut TestAppContext) {
        let (view, cx) = open(&ten_thousand_lines(), cx);
        wheel(cx, 0.0, -3.0, Modifiers::default());
        close_to(scroll(&view, cx).top(), 50.0);
        wheel(
            cx,
            0.0,
            -3.0,
            Modifiers {
                alt: true,
                ..Default::default()
            },
        );
        close_to(scroll(&view, cx).top(), 300.0);
        wheel(cx, 0.0, 1000.0, Modifiers::default());
        assert_eq!(scroll(&view, cx).top(), 0.0);
    }

    #[gpui::test]
    fn one_notch_can_be_one_screen(cx: &mut TestAppContext) {
        let (view, cx) = open(&ten_thousand_lines(), cx);
        // What GPUI sends with "One screen at a time" in Windows' mouse settings.
        wheel(cx, 0.0, -(u32::MAX as f32), Modifiers::default());
        close_to(scroll(&view, cx).top(), 477.0);
    }

    #[gpui::test]
    fn scrolling_stops_with_the_last_line_at_the_top(cx: &mut TestAppContext) {
        let (view, cx) = open(&ten_thousand_lines(), cx);
        wheel(cx, 0.0, -1e5, Modifiers::default());
        assert_eq!(scroll(&view, cx).top(), 9_999.0 * 19.0);
    }

    #[gpui::test]
    fn alt_z_wraps_long_lines_at_the_edge_of_the_view(cx: &mut TestAppContext) {
        let (view, cx) = open(&"x".repeat(200), cx);
        cx.simulate_keystrokes("alt-z");
        // 852 - 19 - numbers 3 x 8.4 = 25 - 26 = 782 px of text, (782 - 14 - 2) / 8.4: 91
        // columns, so rows of 91, 91 and 18.
        let rows = cx.update(|_, cx| view.read(cx).editor.view_row_count());
        assert_eq!(rows, 3);
        let size = scroll(&view, cx).size();
        assert_eq!(size.content_height, 3.0 * 19.0 + 477.0 - 19.0);
        wheel(cx, -3.0, 0.0, Modifiers::default());
        assert_eq!(scroll(&view, cx).left(), 0.0);
        // End goes to the end of the row, and the cursor stays in it.
        cx.simulate_keystrokes("end");
        let (head, row) = cx.update(|_, cx| {
            let editor = &view.read(cx).editor;
            (editor.primary().head, editor.view_heads()[0].row)
        });
        assert_eq!((head, row), (Position::new(1, 92), 1));
        cx.simulate_keystrokes("alt-z");
        let rows = cx.update(|_, cx| view.read(cx).editor.view_row_count());
        assert_eq!(rows, 1);
    }

    #[gpui::test]
    fn long_lines_scroll_sideways(cx: &mut TestAppContext) {
        let (view, cx) = open(&"x".repeat(200), cx);
        wheel(cx, -3.0, 0.0, Modifiers::default());
        close_to(scroll(&view, cx).left(), 50.0);
    }

    #[gpui::test]
    fn dragging_the_slider_scrolls(cx: &mut TestAppContext) {
        let (view, cx) = open(&ten_thousand_lines(), cx);
        let none = Modifiers::default();
        let left = MouseButton::Left;
        cx.simulate_mouse_move(point(px(845.0), px(5.0)), None, none);
        cx.simulate_mouse_down(point(px(845.0), px(5.0)), left, none);
        assert_eq!(scroll(&view, cx).top(), 0.0, "no jump when the drag starts");
        // The slider is 20 px, so 457 px of track cover 189981 px of text.
        cx.simulate_mouse_move(point(px(845.0), px(105.0)), left, none);
        close_to(scroll(&view, cx).top(), 100.0 * 189_981.0 / 457.0);
        // Far to the side, as with Windows scrollbars, it goes back.
        cx.simulate_mouse_move(point(px(600.0), px(105.0)), left, none);
        assert_eq!(scroll(&view, cx).top(), 0.0);
        cx.simulate_mouse_up(point(px(600.0), px(105.0)), left, none);
        cx.simulate_mouse_move(point(px(845.0), px(205.0)), None, none);
        assert_eq!(scroll(&view, cx).top(), 0.0, "the drag has ended");
    }

    #[gpui::test]
    fn clicking_the_track_jumps_there(cx: &mut TestAppContext) {
        let (view, cx) = open(&ten_thousand_lines(), cx);
        let at = point(px(845.0), px(238.5));
        cx.simulate_mouse_move(at, None, Modifiers::default());
        cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::default());
        close_to(scroll(&view, cx).top(), 189_981.0 / 2.0);
    }

    /// Lets pending work finish, such as drawing, and looks at the view.
    fn look<R>(
        view: &Entity<EditorView>,
        cx: &mut VisualTestContext,
        read: impl FnOnce(&EditorView) -> R,
    ) -> R {
        cx.run_until_parked();
        cx.update(|_, cx| read(view.read(cx)))
    }

    #[gpui::test]
    fn the_cursor_blinks_and_is_visible_after_a_key(cx: &mut TestAppContext) {
        let (view, cx) = open("text", cx);
        let visible = |cx: &mut VisualTestContext| look(&view, cx, |view| view.cursor_visible);
        assert!(visible(cx));
        cx.executor().advance_clock(Duration::from_millis(500));
        assert!(!visible(cx));
        cx.simulate_keystrokes("right");
        assert!(visible(cx));
        cx.executor().advance_clock(Duration::from_millis(400));
        assert!(visible(cx));
        cx.executor().advance_clock(Duration::from_millis(100));
        assert!(!visible(cx));
    }

    #[gpui::test]
    fn without_focus_nothing_blinks(cx: &mut TestAppContext) {
        let (view, cx) = open("text", cx);
        assert!(look(&view, cx, |view| view.focused && view.blink.is_some()));
        cx.deactivate_window();
        assert!(look(&view, cx, |view| !view.focused && view.blink.is_none()));
    }

    #[gpui::test]
    fn moving_the_cursor_scrolls_it_into_view(cx: &mut TestAppContext) {
        let (view, cx) = open(&ten_thousand_lines(), cx);
        cx.simulate_keystrokes("pagedown");
        // 25 whole lines in view, so line 24, with the 4 lines below it that sticky scroll's 5
        // lines above it come with, and one more.
        assert_eq!(scroll(&view, cx).top(), 29.0 * 19.0 - 477.0);
        cx.simulate_keystrokes("down");
        assert_eq!(scroll(&view, cx).top(), 30.0 * 19.0 - 477.0);
        cx.simulate_keystrokes("ctrl-end");
        assert_eq!(scroll(&view, cx).top(), 10_005.0 * 19.0 - 477.0);
        cx.simulate_keystrokes("ctrl-home");
        assert_eq!(scroll(&view, cx).top(), 0.0);
        // All text is selected, and nothing scrolls.
        cx.simulate_keystrokes("ctrl-a");
        assert_eq!(scroll(&view, cx).top(), 0.0);
    }

    #[gpui::test]
    fn the_end_of_a_long_line_scrolls_into_view(cx: &mut TestAppContext) {
        let (view, cx) = open(&format!("{}\nx", "x".repeat(200)), cx);
        cx.simulate_keystrokes("end");
        // The end of the line and 15 px, left of the vertical scrollbar.
        let width = 852.0 - 70.0 - 14.0;
        close_to(scroll(&view, cx).left(), 200.0 * 8.4 + 15.0 - width);
        cx.simulate_keystrokes("home");
        assert_eq!(scroll(&view, cx).left(), 0.0);
    }

    #[gpui::test]
    fn a_shorter_text_is_narrower_again(cx: &mut TestAppContext) {
        let (view, cx) = open(&"x".repeat(200), cx);
        cx.simulate_keystrokes("ctrl-a delete");
        let width = scroll(&view, cx).size().content_width;
        close_to(width, 4.0 * 8.4 + 14.0);
    }
}
