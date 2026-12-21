//! A one-line text box, as the find widget's inputs. Its text is an `Editor`, so the keys move,
//! select, delete, undo and use the clipboard as in the editor. Line breaks show as ⏎ and tabs
//! as spaces, one character each, so a place in the text is a place on the screen.

use std::ops::Range;

use buffer::{Eol, Position, Selection, TextBuffer};
use editor::{Clip, Editor, EditorOptions, Motion};
use gpui::{
    App, Bounds, ClipboardItem, Context, CursorStyle, ElementInputHandler, EntityInputHandler,
    EventEmitter, FocusHandle, Focusable, KeyContext, MouseButton, MouseDownEvent, MouseMoveEvent,
    Pixels, Point, Render, ShapedLine, SharedString, TextRun, UTF16Selection, Window, canvas, div,
    fill, point, prelude::*, px, rgba, size,
};
use settings::Value;

use crate::active_theme;
use crate::colors::Colors;
use crate::commands::{self, Command};
use crate::keymap::RunCommand;

/// The size of the text in VS Code's find widget.
const FONT_SIZE: Pixels = px(13.0);
const CURSOR_WIDTH: Pixels = px(1.0);

/// The commands that work in a text box, besides the cursor moves. The others go to the editor
/// around it.
const EDITS: [&str; 11] = [
    "editor.action.selectAll",
    "deleteLeft",
    "deleteRight",
    "deleteWordLeft",
    "deleteWordRight",
    "undo",
    "redo",
    "type",
    "editor.action.clipboardCopyAction",
    "editor.action.clipboardCutAction",
    "editor.action.clipboardPasteAction",
];

/// The command Enter runs in a text box: typing a line break, which a box does not take.
pub fn is_line_break(command: &crate::keymap::RunCommand) -> bool {
    command.id == "type" && command.args.get("text").and_then(Value::as_str) == Some("\n")
}

pub enum FieldEvent {
    /// The keyboard, the mouse or an input method changed the text.
    Changed,
    /// A click put the keyboard here.
    Focused,
}

pub struct TextField {
    pub editor: Editor,
    placeholder: SharedString,
    /// The key that is true while this box has the focus, such as `findInputFocussed`.
    context: &'static str,
    focus: FocusHandle,
    /// Text that an input method is still composing, as characters before and after the cursor.
    composing: Option<(usize, usize)>,
    /// How far the text is scrolled to the left.
    scroll: Pixels,
    /// The text as last drawn, and where.
    drawn: Option<(Point<Pixels>, ShapedLine)>,
    /// The mouse button is down in the box.
    selecting: bool,
}

impl EventEmitter<FieldEvent> for TextField {}

fn field_editor(text: &str) -> Editor {
    Editor::new(TextBuffer::new(text, Eol::Lf), EditorOptions::default())
}

/// The text as it shows.
fn display(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            '\n' => '⏎',
            '\t' => ' ',
            c => c,
        })
        .collect()
}

fn byte_offset(text: &str, chars: usize) -> usize {
    text.char_indices()
        .nth(chars)
        .map_or(text.len(), |(i, _)| i)
}

fn utf16_to_chars(text: &str, units: usize) -> usize {
    let mut seen = 0;
    text.chars()
        .take_while(|c| {
            seen += c.len_utf16();
            seen <= units
        })
        .count()
}

fn chars_to_utf16(text: &str, chars: usize) -> usize {
    text.chars().take(chars).map(char::len_utf16).sum()
}

impl TextField {
    pub fn new(placeholder: &str, context: &'static str, cx: &mut Context<Self>) -> Self {
        Self {
            editor: field_editor(""),
            placeholder: placeholder.to_owned().into(),
            context,
            focus: cx.focus_handle(),
            composing: None,
            scroll: px(0.0),
            drawn: None,
            selecting: false,
        }
    }

    pub fn text(&self) -> String {
        self.editor.buffer().text()
    }

    /// Replaces the text without telling: the find state already has it. Undo starts over.
    pub fn set_text(&mut self, text: &str, cx: &mut Context<Self>) {
        if self.text() != text {
            self.editor = field_editor(text);
            self.composing = None;
            cx.notify();
        }
    }

    /// Takes the focus and selects all, as VS Code does when Ctrl+F lands in the box.
    pub fn focus_and_select(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.editor.select_all();
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// Selects these characters, as a rename selects a name without its extension.
    pub fn select_chars(&mut self, range: Range<usize>, cx: &mut Context<Self>) {
        self.select(range.start, range.end);
        cx.notify();
    }

    /// Nothing selected, and the cursor after the last character.
    pub fn cursor_at_end(&self) -> bool {
        let (anchor, head) = self.selected();
        anchor == head && head == self.text().chars().count()
    }

    pub fn set_placeholder(&mut self, placeholder: &str, cx: &mut Context<Self>) {
        self.placeholder = placeholder.to_owned().into();
        cx.notify();
    }

    pub fn is_focused(&self, window: &Window) -> bool {
        self.focus.is_focused(window)
    }

    fn offset(&self, at: Position) -> usize {
        self.editor.buffer().offset_at(at)
    }

    fn position(&self, offset: usize) -> Position {
        self.editor.buffer().position_at(offset)
    }

    /// The selection as character offsets: anchor and cursor.
    fn selected(&self) -> (usize, usize) {
        let Selection { anchor, head } = self.editor.primary();
        (self.offset(anchor), self.offset(head))
    }

    fn select(&mut self, anchor: usize, head: usize) {
        let selection = Selection::new(self.position(anchor), self.position(head));
        self.editor.set_selections(&[selection]);
    }

    fn after_change(&mut self, before: &str, cx: &mut Context<Self>) {
        if self.text() != before {
            cx.emit(FieldEvent::Changed);
        }
        cx.notify();
    }

    /// Runs a command on the box. Returns false when it is not one for a text box.
    pub fn run(&mut self, id: &str, args: &Value, cx: &mut Context<Self>) -> bool {
        let before = self.text();
        match commands::find(id) {
            // The editor goes through the history of searches with these. That is not here.
            Some(Command::Move(
                Motion::Up | Motion::Down | Motion::PageUp | Motion::PageDown,
                _,
            ))
            | Some(Command::ColumnSelect(_)) => return true,
            Some(Command::Move(motion, select)) => self.editor.move_cursors(*motion, *select),
            _ if !EDITS.contains(&id) => return false,
            _ if self.composing.is_some() => return true,
            _ => match id {
                "type" => {
                    // Enter searches; line breaks come with the clipboard only.
                    let text = args.get("text").and_then(Value::as_str).unwrap_or("");
                    if text != "\n" {
                        self.editor.type_text(text);
                    }
                }
                "editor.action.clipboardCopyAction" | "editor.action.clipboardCutAction" => {
                    let (anchor, head) = self.selected();
                    if anchor != head {
                        let range = anchor.min(head)..anchor.max(head);
                        let text: String =
                            before.chars().skip(range.start).take(range.len()).collect();
                        cx.write_to_clipboard(ClipboardItem::new_string(text));
                        if id == "editor.action.clipboardCutAction" {
                            self.editor.type_text("");
                        }
                    }
                }
                "editor.action.clipboardPasteAction" => {
                    if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                        self.editor.paste(&Clip::from_clipboard(text, None));
                    }
                }
                _ => {
                    if let Some(Command::Edit(edit, _)) = commands::find(id) {
                        edit(&mut self.editor);
                    }
                }
            },
        }
        self.after_change(&before, cx);
        true
    }

    fn key_context(&self) -> KeyContext {
        let mut context = KeyContext::default();
        for key in ["inputFocus", "textInputFocus", self.context] {
            context.add(key);
        }
        if self.context == "quickInputFocus" && self.cursor_at_end() {
            context.add("cursorAtEndOfQuickInputBox");
        }
        context
    }

    /// The character offset at a point in the window.
    fn offset_at_point(&self, point: Point<Pixels>) -> Option<usize> {
        let (origin, shaped) = self.drawn.as_ref()?;
        let byte = shaped.closest_index_for_x(point.x - origin.x);
        Some(shaped.text[..byte].chars().count())
    }

    fn press(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if !self.focus.is_focused(window) {
            window.focus(&self.focus, cx);
            cx.emit(FieldEvent::Focused);
        }
        if self.composing.is_some() {
            return;
        }
        let Some(at) = self.offset_at_point(event.position) else {
            return;
        };
        let anchor = if event.modifiers.shift {
            self.selected().0
        } else {
            at
        };
        if event.click_count >= 2 {
            self.select(0, self.editor.buffer().len_chars());
        } else {
            self.select(anchor, at);
        }
        self.selecting = true;
        cx.notify();
    }

    fn drag(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        if !self.selecting || event.pressed_button != Some(MouseButton::Left) {
            self.selecting = false;
            return;
        }
        if let Some(at) = self.offset_at_point(event.position) {
            let anchor = self.selected().0;
            self.select(anchor, at);
            cx.notify();
        }
    }

    /// Shapes the text and scrolls so that the cursor is in view.
    fn prepaint(&mut self, bounds: Bounds<Pixels>, colors: &Colors, window: &mut Window) -> Frame {
        let text = self.text();
        let style = window.text_style();
        let (shown, color) = if text.is_empty() {
            (self.placeholder.to_string(), colors.input_placeholder)
        } else {
            (display(&text), colors.input_fg)
        };
        let run = TextRun {
            len: shown.len(),
            font: style.font(),
            color: rgba(color).into(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let shaped = window
            .text_system()
            .shape_line(shown.into(), FONT_SIZE, &[run], None);
        let line_height = window.line_height().min(bounds.size.height);
        let (anchor, head) = if text.is_empty() {
            (0, 0)
        } else {
            self.selected()
        };
        let x = |chars: usize| shaped.x_for_index(byte_offset(&shaped.text, chars));
        let cursor_x = x(head);
        let width = bounds.size.width - CURSOR_WIDTH;
        if cursor_x - self.scroll > width {
            self.scroll = cursor_x - width;
        } else if cursor_x < self.scroll {
            self.scroll = cursor_x;
        }
        self.scroll = self.scroll.min((shaped.width() - width).max(px(0.0)));
        let top = bounds.top() + (bounds.size.height - line_height) / 2.0;
        let origin = point(bounds.left() - self.scroll, top);
        let selection = (anchor != head).then(|| {
            let (from, to) = (x(anchor.min(head)), x(anchor.max(head)));
            Bounds::new(point(origin.x + from, top), size(to - from, line_height))
        });
        let cursor = Bounds::new(
            point(origin.x + cursor_x, top),
            size(CURSOR_WIDTH, line_height),
        );
        let composing = self.composing.map(|(before, after)| {
            let (from, to) = (x(head.saturating_sub(before)), x(head + after));
            let y = top + line_height - px(1.0);
            Bounds::new(point(origin.x + from, y), size(to - from, px(1.0)))
        });
        self.drawn = Some((origin, shaped.clone()));
        Frame {
            origin,
            line_height,
            shaped,
            selection,
            cursor,
            composing,
        }
    }
}

struct Frame {
    origin: Point<Pixels>,
    line_height: Pixels,
    shaped: ShapedLine,
    selection: Option<Bounds<Pixels>>,
    cursor: Bounds<Pixels>,
    composing: Option<Bounds<Pixels>>,
}

impl Focusable for TextField {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for TextField {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (prepainted, painted) = (cx.entity(), cx.entity());
        div()
            .key_context(self.key_context())
            .track_focus(&self.focus)
            .on_action(cx.listener(|field, command: &RunCommand, _, cx| {
                if !field.run(&command.id, &command.args, cx) {
                    cx.propagate();
                }
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|field, event, window, cx| {
                    cx.stop_propagation();
                    field.press(event, window, cx);
                }),
            )
            .on_mouse_move(cx.listener(|field, event, _, cx| field.drag(event, cx)))
            .cursor(CursorStyle::IBeam)
            .flex_1()
            .min_w(px(0.0))
            .h_full()
            .text_size(FONT_SIZE)
            .child(
                canvas(
                    move |bounds, window, cx| {
                        let colors = active_theme::colors(cx);
                        prepainted.update(cx, |field, _| field.prepaint(bounds, &colors, window))
                    },
                    move |bounds, frame, window, cx| {
                        let focus = painted.read(cx).focus.clone();
                        let focused = focus.is_focused(window);
                        let colors = active_theme::colors(cx);
                        window.with_content_mask(Some(gpui::ContentMask { bounds }), |window| {
                            if let Some(selection) = frame.selection {
                                let color = if focused {
                                    colors.selection
                                } else {
                                    colors.selection_inactive
                                };
                                window.paint_quad(fill(selection, rgba(color)));
                            }
                            let _ = frame.shaped.paint(
                                frame.origin,
                                frame.line_height,
                                gpui::TextAlign::Left,
                                None,
                                window,
                                cx,
                            );
                            if let Some(underline) = frame.composing {
                                window.paint_quad(fill(underline, rgba(colors.input_fg)));
                            }
                            if focused {
                                window.paint_quad(fill(frame.cursor, rgba(colors.input_cursor)));
                            }
                        });
                        window.handle_input(&focus, ElementInputHandler::new(bounds, painted), cx);
                    },
                )
                .size_full(),
            )
    }
}

impl EntityInputHandler for TextField {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        _adjusted_range: &mut Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        let text = self.text();
        let start = utf16_to_chars(&text, range.start);
        let end = utf16_to_chars(&text, range.end);
        Some(text.chars().skip(start).take(end - start).collect())
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        let text = self.text();
        let (anchor, head) = self.selected();
        let (from, to) = (chars_to_utf16(&text, anchor), chars_to_utf16(&text, head));
        Some(UTF16Selection {
            range: from.min(to)..from.max(to),
            reversed: to < from,
        })
    }

    fn marked_text_range(
        &self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        let (before, after) = self.composing?;
        let text = self.text();
        let head = self.selected().1;
        let start = chars_to_utf16(&text, head.saturating_sub(before));
        Some(start..chars_to_utf16(&text, head + after))
    }

    fn unmark_text(&mut self, _window: &mut Window, _cx: &mut Context<Self>) {
        self.composing = None;
    }

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let before = self.text();
        if let Some(replace) = self.composing.take() {
            self.editor.compose(text, replace, 0);
        } else if text.is_empty() && range.is_none() {
            return;
        } else {
            if let Some(range) = range {
                let (start, end) = (
                    utf16_to_chars(&before, range.start),
                    utf16_to_chars(&before, range.end),
                );
                self.select(start, end);
            }
            // Windows sends Enter and Tab here too.
            let text = text.replace(['\r', '\n', '\t'], "");
            self.editor.type_text(&text);
        }
        self.after_change(&before, cx);
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        selected: Option<Range<usize>>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let before = self.text();
        if text.is_empty() && range.is_none() && self.composing.is_none() {
            return;
        }
        if let Some(range) = range
            && self.composing.is_none()
        {
            let (start, end) = (
                utf16_to_chars(&before, range.start),
                utf16_to_chars(&before, range.end),
            );
            self.select(start, end);
        }
        let caret = selected.map_or(text.chars().count(), |range| {
            utf16_to_chars(text, range.end)
        });
        let after = text.chars().count() - caret;
        let replace = self.composing.take().unwrap_or((0, 0));
        self.editor.compose(text, replace, after);
        self.composing = (!text.is_empty()).then_some((caret, after));
        self.after_change(&before, cx);
    }

    fn bounds_for_range(
        &mut self,
        range: Range<usize>,
        _element_bounds: Bounds<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let (origin, shaped) = self.drawn.as_ref()?;
        let chars = utf16_to_chars(&self.text(), range.start);
        let x = shaped.x_for_index(byte_offset(&shaped.text, chars));
        Some(Bounds::new(
            point(origin.x + x, origin.y),
            size(px(1.0), FONT_SIZE * 1.4),
        ))
    }

    fn character_index_for_point(
        &mut self,
        _point: Point<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_character_shows_as_one() {
        assert_eq!(display("a\tb\nc🐶"), "a b⏎c🐶");
        assert_eq!(display("a\tb\nc🐶").chars().count(), 6);
    }

    #[test]
    fn offsets_count_utf16_units() {
        let text = "a🐶b";
        assert_eq!(
            [0, 1, 3, 4].map(|units| utf16_to_chars(text, units)),
            [0, 1, 2, 3]
        );
        assert_eq!(
            [0, 1, 2, 3].map(|chars| chars_to_utf16(text, chars)),
            [0, 1, 3, 4]
        );
    }
}
