//! The find widget at the top right of an editor, and the commands of find and replace. Follows
//! VS Code 1.150.0's `src/vs/editor/contrib/find/browser/findWidget.ts`, `findWidget.css` and
//! `findController.ts`; the work itself is `editor::find`.

use editor::{FindArgs, FindFocus, FindToggle, MATCHES_LIMIT, RESEARCH_DELAY};
use gpui::{
    AnyElement, ClickEvent, Context, Entity, Focusable, KeyDownEvent, MouseButton, SharedString,
    Subscription, Task, Window, div, prelude::*, px, rgba, svg,
};
use settings::Value;

use crate::active_theme;
use crate::editor_view::{EditorView, Reveal, VERTICAL_SCROLLBAR_WIDTH};
use crate::text_field::{FieldEvent, TextField};

/// `FIND_WIDGET_INITIAL_WIDTH`, and the height of one row (`FIND_INPUT_AREA_HEIGHT`).
const WIDTH: f32 = 419.0;
const ROW_HEIGHT: f32 = 33.0;
/// The find and replace inputs, with their toggles (`FIND_INPUT_AREA_WIDTH`).
const INPUT_WIDTH: f32 = 221.0;
const INPUT_HEIGHT: f32 = 25.0;
/// `MAX_MATCHES_COUNT_WIDTH`
const MATCHES_WIDTH: f32 = 69.0;
const BUTTON_SIZE: f32 = 22.0;
const TOGGLE_SIZE: f32 = 20.0;
const ICON_SIZE: f32 = 16.0;

/// Lucide's icons (`icons/LICENSE-LUCIDE`), as the paths inside their 24 px box.
#[derive(Clone, Copy)]
pub(crate) enum Icon {
    ChevronRight,
    ChevronDown,
    CaseSensitive,
    WholeWord,
    Regex,
    CaseUpper,
    ArrowUp,
    ArrowDown,
    TextSelect,
    X,
    Replace,
    ReplaceAll,
}

impl Icon {
    fn shapes(self) -> &'static str {
        match self {
            Icon::ChevronRight => r#"<path d="m9 18 6-6-6-6"/>"#,
            Icon::ChevronDown => r#"<path d="m6 9 6 6 6-6"/>"#,
            Icon::CaseSensitive => {
                r#"<path d="m2 16 4.039-9.69a.5.5 0 0 1 .923 0L11 16"/><path d="M22 9v7"/><path d="M3.304 13h6.392"/><circle cx="18.5" cy="12.5" r="3.5"/>"#
            }
            Icon::WholeWord => {
                r#"<circle cx="7" cy="12" r="3"/><path d="M10 9v6"/><circle cx="17" cy="12" r="3"/><path d="M14 7v8"/><path d="M22 17v1c0 .5-.5 1-1 1H3c-.5 0-1-.5-1-1v-1"/>"#
            }
            Icon::Regex => {
                r#"<path d="M17 3v10"/><path d="m12.67 5.5 8.66 5"/><path d="m12.67 10.5 8.66-5"/><path d="M9 17a2 2 0 0 0-2-2H5a2 2 0 0 0-2 2v2a2 2 0 0 0 2 2h2a2 2 0 0 0 2-2z"/>"#
            }
            Icon::CaseUpper => {
                r#"<path d="M15 11h4.5a1 1 0 0 1 0 5h-4a.5.5 0 0 1-.5-.5v-9a.5.5 0 0 1 .5-.5h3a1 1 0 0 1 0 5"/><path d="m2 16 4.039-9.69a.5.5 0 0 1 .923 0L11 16"/><path d="M3.304 13h6.392"/>"#
            }
            Icon::ArrowUp => r#"<path d="m5 12 7-7 7 7"/><path d="M12 19V5"/>"#,
            Icon::ArrowDown => r#"<path d="M12 5v14"/><path d="m19 12-7 7-7-7"/>"#,
            Icon::TextSelect => {
                r#"<path d="M14 21h1"/><path d="M14 3h1"/><path d="M19 3a2 2 0 0 1 2 2"/><path d="M21 14v1"/><path d="M21 19a2 2 0 0 1-2 2"/><path d="M21 9v1"/><path d="M3 14v1"/><path d="M3 9v1"/><path d="M5 21a2 2 0 0 1-2-2"/><path d="M5 3a2 2 0 0 0-2 2"/><path d="M7 12h10"/><path d="M7 16h6"/><path d="M7 8h8"/><path d="M9 21h1"/><path d="M9 3h1"/>"#
            }
            Icon::X => r#"<path d="M18 6 6 18"/><path d="m6 6 12 12"/>"#,
            Icon::Replace => {
                r#"<path d="M14 4a1 1 0 0 1 1-1"/><path d="M15 10a1 1 0 0 1-1-1"/><path d="M21 4a1 1 0 0 0-1-1"/><path d="M21 9a1 1 0 0 1-1 1"/><path d="m3 7 3 3 3-3"/><path d="M6 10V5a2 2 0 0 1 2-2h2"/><rect x="3" y="14" width="7" height="7" rx="1"/>"#
            }
            Icon::ReplaceAll => {
                r#"<path d="M14 14a1 1 0 0 1 1 1v5a1 1 0 0 1-1 1"/><path d="M14 4a1 1 0 0 1 1-1"/><path d="M15 10a1 1 0 0 1-1-1"/><path d="M19 14a1 1 0 0 1 1 1v5a1 1 0 0 1-1 1"/><path d="M21 4a1 1 0 0 0-1-1"/><path d="M21 9a1 1 0 0 1-1 1"/><path d="m3 7 3 3 3-3"/><path d="M6 10V5a2 2 0 0 1 2-2h2"/><rect x="3" y="14" width="7" height="7" rx="1"/>"#
            }
        }
    }

    fn svg(self) -> String {
        format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">{}</svg>"##,
            self.shapes()
        )
    }
}

/// The two inputs of the widget.
pub struct FindFields {
    pub find: Entity<TextField>,
    pub replace: Entity<TextField>,
    /// The find state's search and replace strings when the fields were last set from them. As
    /// in VS Code, a field is set again only when its string in the state changed: with
    /// `editor.find.findOnType` off, what is typed stays until Enter searches for it.
    shown: (String, String),
    /// Runs the search that waits in a very large text.
    waiting: Option<Task<()>>,
    _subscriptions: [Subscription; 2],
}

impl FindFields {
    pub fn new(cx: &mut Context<EditorView>) -> Self {
        let find = cx.new(|cx| TextField::new("Find", "findInputFocussed", cx));
        let replace = cx.new(|cx| TextField::new("Replace", "replaceInputFocussed", cx));
        let subscriptions = [
            cx.subscribe(&find, |view, field, event, cx| match event {
                // The cursor goes to the next match as you type, unless `editor.find.findOnType`
                // is off.
                FieldEvent::Changed if view.editor.options().find.find_on_type => {
                    let text = field.read(cx).text();
                    view.change_find_and_reveal(
                        editor::FindChange {
                            search_string: Some(text),
                            ..editor::FindChange::default()
                        },
                        true,
                        cx,
                    );
                }
                FieldEvent::Changed => {}
                FieldEvent::Focused => view.find_input_focused(cx),
            }),
            cx.subscribe(&replace, |view, field, event, cx| match event {
                FieldEvent::Changed => {
                    let text = field.read(cx).text();
                    view.change_find_and_reveal(
                        editor::FindChange {
                            replace_string: Some(text),
                            ..editor::FindChange::default()
                        },
                        false,
                        cx,
                    );
                }
                FieldEvent::Focused => view.find_input_focused(cx),
            }),
        ];
        Self {
            find,
            replace,
            shown: (String::new(), String::new()),
            waiting: None,
            _subscriptions: subscriptions,
        }
    }
}

/// A find command.
pub type FindCommand = fn(&mut EditorView, &Value, &mut Window, &mut Context<EditorView>);

/// The commands, with VS Code's ids.
pub const FIND_COMMANDS: &[(&str, FindCommand)] = &[
    ("actions.find", |view, _, window, cx| {
        let focus = view.editor.start_find_action();
        view.after_find(focus, window, cx);
    }),
    (
        "editor.action.startFindReplaceAction",
        |view, _, window, cx| {
            let in_find = view.find_fields.find.read(cx).is_focused(window);
            let focus = view.editor.start_find_replace_action(in_find);
            view.after_find(focus, window, cx);
        },
    ),
    ("editor.actions.findWithArgs", |view, args, window, cx| {
        let focus = view.editor.start_find_with_args(find_args(args));
        view.after_find(focus, window, cx);
    }),
    ("actions.findWithSelection", |view, _, window, cx| {
        let focus = view.editor.start_find_with_selection();
        view.after_find(focus, window, cx);
    }),
    (
        "editor.action.nextMatchFindAction",
        |view, _, window, cx| {
            let in_find = view.find_fields.find.read(cx).is_focused(window);
            if in_find && !view.editor.options().find.find_on_type {
                // Without `editor.find.findOnType`, Enter searches.
                let text = view.find_fields.find.read(cx).text();
                let change = editor::FindChange {
                    search_string: Some(text),
                    ..editor::FindChange::default()
                };
                view.editor.change_find(change, true);
            }
            let focus = view.editor.find_match_action(true, in_find);
            view.after_find(focus, window, cx);
        },
    ),
    (
        "editor.action.previousMatchFindAction",
        |view, _, window, cx| {
            let in_find = view.find_fields.find.read(cx).is_focused(window);
            let focus = view.editor.find_match_action(false, in_find);
            view.after_find(focus, window, cx);
        },
    ),
    (
        "editor.action.nextSelectionMatchFindAction",
        |view, _, window, cx| {
            let focus = view.editor.selection_match_find_action(true);
            view.after_find(focus, window, cx);
        },
    ),
    (
        "editor.action.previousSelectionMatchFindAction",
        |view, _, window, cx| {
            let focus = view.editor.selection_match_find_action(false);
            view.after_find(focus, window, cx);
        },
    ),
    ("closeFindWidget", |view, _, window, cx| {
        view.editor.close_find();
        view.after_find(FindFocus::Editor, window, cx);
    }),
    ("toggleFindCaseSensitive", |view, _, window, cx| {
        view.editor.toggle_find(FindToggle::MatchCase);
        view.after_find(FindFocus::Keep, window, cx);
    }),
    ("toggleFindWholeWord", |view, _, window, cx| {
        view.editor.toggle_find(FindToggle::WholeWord);
        view.after_find(FindFocus::Keep, window, cx);
    }),
    ("toggleFindRegex", |view, _, window, cx| {
        view.editor.toggle_find(FindToggle::Regex);
        view.after_find(FindFocus::Keep, window, cx);
    }),
    ("togglePreserveCase", |view, _, window, cx| {
        view.editor.toggle_find(FindToggle::PreserveCase);
        view.after_find(FindFocus::Keep, window, cx);
    }),
    ("toggleFindInSelection", |view, _, window, cx| {
        view.editor.toggle_find_in_selection();
        view.after_find(FindFocus::Keep, window, cx);
    }),
    ("editor.action.replaceOne", |view, _, window, cx| {
        view.editor.replace_one();
        view.after_find(FindFocus::Keep, window, cx);
    }),
    ("editor.action.replaceAll", |view, _, window, cx| {
        view.editor.replace_all();
        view.after_find(FindFocus::Keep, window, cx);
    }),
    // VS Code puts the keyboard in the text, for typing at every match.
    ("editor.action.selectAllMatches", |view, _, window, cx| {
        view.editor.select_all_matches();
        view.after_find(FindFocus::Editor, window, cx);
    }),
];

/// The arguments of `editor.actions.findWithArgs`, as VS Code reads them.
fn find_args(args: &Value) -> FindArgs {
    let text = |key: &str| args.get(key).and_then(Value::as_str).map(str::to_owned);
    let flag = |key: &str| args.get(key).and_then(Value::as_bool);
    FindArgs {
        search_string: text("searchString"),
        replace_string: text("replaceString"),
        is_regex: flag("isRegex"),
        match_whole_word: flag("matchWholeWord"),
        is_case_sensitive: flag("isCaseSensitive"),
        preserve_case: flag("preserveCase"),
        find_in_selection: flag("findInSelection"),
    }
}

impl EditorView {
    /// After a find command: the inputs show the find state, the keyboard goes where the
    /// command says, and the match comes into view.
    fn after_find(&mut self, focus: FindFocus, window: &mut Window, cx: &mut Context<Self>) {
        self.search_later(cx);
        let state = self.editor.find_state();
        let (search, replace) = (state.search_string.clone(), state.replace_string.clone());
        let FindFields {
            find,
            replace: replace_field,
            shown,
            ..
        } = &mut self.find_fields;
        if search != shown.0 {
            find.update(cx, |field, cx| field.set_text(&search, cx));
            shown.0 = search;
        }
        if replace != shown.1 {
            replace_field.update(cx, |field, cx| field.set_text(&replace, cx));
            shown.1 = replace;
        }
        match focus {
            FindFocus::Keep => {}
            FindFocus::FindInput => {
                find.update(cx, |field, cx| field.focus_and_select(window, cx));
                self.find_input_focused(cx);
            }
            FindFocus::ReplaceInput => {
                replace_field.update(cx, |field, cx| field.focus_and_select(window, cx));
                self.find_input_focused(cx);
            }
            FindFocus::Editor => window.focus(&self.focus_handle(cx), cx),
        }
        self.reveal_find(cx);
    }

    /// Scrolls the selection into view when a find command or the find input moved it.
    fn reveal_find(&mut self, cx: &mut Context<Self>) {
        let selections = self.editor.selections();
        if self.find_selections.as_ref() != Some(&selections) {
            self.find_selections = Some(selections);
            self.changed(Reveal::LastInCenter, cx);
        } else {
            cx.notify();
        }
    }

    fn change_find_and_reveal(
        &mut self,
        change: editor::FindChange,
        move_cursor: bool,
        cx: &mut Context<Self>,
    ) {
        self.find_selections = Some(self.editor.selections());
        self.editor.change_find(change, move_cursor);
        self.search_later(cx);
        self.reveal_find(cx);
    }

    /// In a very large text a new search waits, as in VS Code: it runs after `RESEARCH_DELAY`
    /// without another change. A newer search replaces the waiting one.
    fn search_later(&mut self, cx: &mut Context<Self>) {
        if !self.editor.find_search_pending() {
            return;
        }
        self.find_fields.waiting = Some(cx.spawn(async move |view, cx| {
            cx.background_executor().timer(RESEARCH_DELAY).await;
            let _ = view.update(cx, |view, cx| {
                view.editor.run_pending_find();
                view.reveal_find(cx);
            });
        }));
    }

    fn find_input_focused(&mut self, cx: &mut Context<Self>) {
        self.find_selections = Some(self.editor.selections());
        self.editor.find_input_focused();
        self.reveal_find(cx);
    }

    /// Runs a find command. Returns false when there is none with this id.
    pub fn run_find(
        &mut self,
        id: &str,
        args: &Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some((_, run)) = FIND_COMMANDS.iter().find(|(known, _)| *known == id) else {
            return false;
        };
        self.find_selections = Some(self.editor.selections());
        run(self, args, window, cx);
        true
    }

    /// Tab goes from the find input to the replace input, and Shift+Tab back.
    fn find_tab(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if event.keystroke.key != "tab" || event.keystroke.modifiers.control {
            return;
        }
        let FindFields { find, replace, .. } = &self.find_fields;
        let (in_find, in_replace) = (
            find.read(cx).is_focused(window),
            replace.read(cx).is_focused(window),
        );
        let replace_shown = self.editor.find_state().is_replace_revealed;
        let shift = event.keystroke.modifiers.shift;
        if in_find && !shift && replace_shown {
            replace.update(cx, |field, cx| field.focus_and_select(window, cx));
        } else if in_replace && shift {
            find.update(cx, |field, cx| field.focus_and_select(window, cx));
        } else if !in_find && !in_replace {
            return;
        }
        cx.stop_propagation();
    }
}

/// What the match count says: `_updateMatchesCount`.
pub fn matches_label(position: usize, count: usize) -> String {
    if count == 0 {
        return "No results".into();
    }
    let count = if count >= MATCHES_LIMIT {
        format!("{count}+")
    } else {
        count.to_string()
    };
    let position = if position == 0 {
        "?".to_owned()
    } else {
        position.to_string()
    };
    format!("{position} of {count}")
}

pub(crate) fn icon(icon: Icon, color: u32) -> impl IntoElement {
    svg()
        .data(icon.svg().as_bytes())
        .size(px(ICON_SIZE))
        .flex_none()
        .text_color(rgba(color))
}

/// Runs a command when clicked.
fn on_click(
    id: &'static str,
    cx: &mut Context<EditorView>,
) -> impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static {
    cx.listener(move |view, _: &ClickEvent, window, cx| {
        view.run_find(id, &Value::Null, window, cx);
    })
}

fn button(
    name: &'static str,
    symbol: Icon,
    enabled: bool,
    command: &'static str,
    cx: &mut Context<EditorView>,
) -> impl IntoElement {
    let colors = active_theme::colors(cx);
    let color = if enabled {
        colors.icon
    } else {
        colors.icon_disabled
    };
    div()
        .id(name)
        .debug_selector(move || name.into())
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .size(px(BUTTON_SIZE))
        .ml(px(3.0))
        .rounded(px(5.0))
        .when(enabled, |button| {
            button
                .hover(move |style| style.bg(rgba(colors.toolbar_hover)))
                .on_click(on_click(command, cx))
        })
        .child(icon(symbol, color))
}

fn toggle(
    name: &'static str,
    symbol: Icon,
    checked: bool,
    command: &'static str,
    cx: &mut Context<EditorView>,
) -> impl IntoElement {
    let colors = active_theme::colors(cx);
    let color = if checked {
        colors.option_active_fg
    } else {
        colors.icon
    };
    div()
        .id(name)
        .debug_selector(move || name.into())
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .size(px(TOGGLE_SIZE))
        .ml(px(2.0))
        .rounded(px(3.0))
        .border_1()
        .border_color(rgba(if checked {
            colors.option_active_border
        } else {
            0
        }))
        .when(checked, |toggle| toggle.bg(rgba(colors.option_active_bg)))
        .hover(move |style| style.bg(rgba(colors.option_hover)))
        .on_click(on_click(command, cx))
        .child(icon(symbol, color))
}

/// An input with its toggles inside, at the right.
fn input(
    field: &Entity<TextField>,
    red: bool,
    toggles: Vec<AnyElement>,
    window: &Window,
    cx: &Context<EditorView>,
) -> impl IntoElement {
    let colors = active_theme::colors(cx);
    let border = if red {
        colors.input_error_border
    } else if field.read(cx).is_focused(window) {
        colors.focus_border
    } else {
        colors.input_border
    };
    div()
        .flex_none()
        .flex()
        .flex_row()
        .items_center()
        .w(px(INPUT_WIDTH))
        .h(px(INPUT_HEIGHT))
        .pl(px(4.0))
        .pr(px(2.0))
        .rounded(px(4.0))
        .bg(rgba(colors.input_bg))
        .border_1()
        .border_color(rgba(border))
        .child(field.clone())
        .children(toggles)
}

/// The widget, when it is open.
pub fn find_widget(
    view: &EditorView,
    window: &Window,
    cx: &mut Context<EditorView>,
) -> Option<AnyElement> {
    let state = view.editor.find_state().clone();
    if !state.is_revealed {
        return None;
    }
    let FindFields { find, replace, .. } = &view.find_fields;
    let has_search = !state.search_string.is_empty();
    let no_matches = has_search && state.matches_count == 0;
    let find_toggles = vec![
        toggle(
            "find-match-case",
            Icon::CaseSensitive,
            state.match_case,
            "toggleFindCaseSensitive",
            cx,
        )
        .into_any_element(),
        toggle(
            "find-whole-word",
            Icon::WholeWord,
            state.whole_word,
            "toggleFindWholeWord",
            cx,
        )
        .into_any_element(),
        toggle(
            "find-regex",
            Icon::Regex,
            state.is_regex,
            "toggleFindRegex",
            cx,
        )
        .into_any_element(),
    ];
    let matches = matches_label(state.matches_position, state.matches_count);
    let colors = active_theme::colors(cx);
    let matches_color = if no_matches {
        colors.error_fg
    } else {
        colors.widget_fg
    };
    let navigate = has_search && state.matches_count > 0;
    let in_selection = state.search_scope.is_some();
    let find_row = div()
        .flex()
        .flex_row()
        .items_center()
        .h(px(ROW_HEIGHT))
        .child(input(find, no_matches, find_toggles, window, cx))
        .child(
            div()
                .debug_selector(|| "find-matches".into())
                .flex_none()
                .min_w(px(MATCHES_WIDTH))
                .ml(px(3.0))
                .pl(px(2.0))
                .text_size(px(12.0))
                .text_color(rgba(matches_color))
                .child(SharedString::from(matches)),
        )
        .child(button(
            "find-previous",
            Icon::ArrowUp,
            navigate && state.can_navigate_back(),
            "editor.action.previousMatchFindAction",
            cx,
        ))
        .child(button(
            "find-next",
            Icon::ArrowDown,
            navigate && state.can_navigate_forward(),
            "editor.action.nextMatchFindAction",
            cx,
        ))
        .child(toggle(
            "find-in-selection",
            Icon::TextSelect,
            in_selection,
            "toggleFindInSelection",
            cx,
        ))
        .child(button("find-close", Icon::X, true, "closeFindWidget", cx));
    let replace_row = state.is_replace_revealed.then(|| {
        let preserve = vec![
            toggle(
                "find-preserve-case",
                Icon::CaseUpper,
                state.preserve_case,
                "togglePreserveCase",
                cx,
            )
            .into_any_element(),
        ];
        div()
            .flex()
            .flex_row()
            .items_center()
            .h(px(ROW_HEIGHT))
            .child(input(replace, false, preserve, window, cx))
            .child(button(
                "find-replace-one",
                Icon::Replace,
                has_search,
                "editor.action.replaceOne",
                cx,
            ))
            .child(button(
                "find-replace-all",
                Icon::ReplaceAll,
                has_search,
                "editor.action.replaceAll",
                cx,
            ))
    });
    let height = if state.is_replace_revealed {
        2.0 * ROW_HEIGHT
    } else {
        ROW_HEIGHT
    };
    let replace_icon = if state.is_replace_revealed {
        Icon::ChevronDown
    } else {
        Icon::ChevronRight
    };
    let expand = div()
        .id("find-toggle-replace")
        .debug_selector(|| "find-toggle-replace".into())
        .absolute()
        .top_0()
        .left_0()
        .w(px(18.0))
        .h_full()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(3.0))
        .hover(move |style| style.bg(rgba(colors.toolbar_hover)))
        .on_click(cx.listener(|view, _: &ClickEvent, window, cx| {
            let shown = view.editor.find_state().is_replace_revealed;
            view.editor.change_find(
                editor::FindChange {
                    is_replace_revealed: Some(!shown),
                    ..editor::FindChange::default()
                },
                false,
            );
            let focus = if shown {
                FindFocus::Keep
            } else {
                FindFocus::ReplaceInput
            };
            view.after_find(focus, window, cx);
        }))
        .child(icon(replace_icon, colors.icon));
    let widget = div()
        .id("find-widget")
        .debug_selector(|| "find-widget".into())
        // Clicks and the wheel stay here, and do not reach the text below.
        .occlude()
        .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
        .absolute()
        .top_0()
        .right(px(VERTICAL_SCROLLBAR_WIDTH as f32))
        .w(px(WIDTH))
        .h(px(height + 1.0))
        .pl(px(9.0 + 17.0))
        .pr(px(4.0))
        .flex()
        .flex_col()
        .bg(rgba(colors.widget_bg))
        .border_1()
        .border_t_0()
        .border_color(rgba(colors.widget_border))
        .rounded_b(px(6.0))
        .text_color(rgba(colors.widget_fg))
        .child(expand)
        .child(find_row)
        .children(replace_row);
    Some(widget.into_any_element())
}

/// The key handler for Tab in the inputs.
pub fn on_key_down(
    cx: &mut Context<EditorView>,
) -> impl Fn(&KeyDownEvent, &mut Window, &mut gpui::App) + 'static {
    cx.listener(|view, event: &KeyDownEvent, window, cx| view.find_tab(event, window, cx))
}

#[cfg(test)]
mod tests {
    use buffer::{Position, Selection};
    use gpui::{Bounds, Modifiers, Pixels, TestAppContext, VisualTestContext, point, size};

    use super::*;
    use crate::editor_view::tests::open;

    fn text(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> String {
        cx.update(|_, cx| view.read(cx).editor.buffer().text())
    }

    fn selections(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> Vec<[usize; 4]> {
        cx.update(|_, cx| {
            let ranges = view.read(cx).editor.selections();
            ranges
                .iter()
                .map(|s| {
                    let r = s.range();
                    [r.start.line, r.start.column, r.end.line, r.end.column]
                })
                .collect()
        })
    }

    fn fields(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> (String, String) {
        cx.update(|_, cx| {
            let FindFields { find, replace, .. } = &view.read(cx).find_fields;
            (find.read(cx).text(), replace.read(cx).text())
        })
    }

    fn label(cx: &mut VisualTestContext) -> Option<Bounds<Pixels>> {
        cx.run_until_parked();
        cx.debug_bounds("find-widget")
    }

    #[gpui::test]
    fn ctrl_f_searches_for_the_word_and_enter_goes_on(cx: &mut TestAppContext) {
        let (view, cx) = open("one two\ntwo one\none", cx);
        cx.simulate_keystrokes("ctrl-f");
        assert_eq!(fields(&view, cx).0, "one");
        let widget = label(cx).expect("the widget is open");
        // 852 wide, with a scrollbar of 14 at the right.
        assert_eq!(widget.origin, point(px(852.0 - 14.0 - WIDTH), px(0.0)));
        assert_eq!(widget.size, size(px(WIDTH), px(ROW_HEIGHT + 1.0)));
        // Typing replaces the search, and the cursor goes to the first match after it.
        cx.simulate_input("tw");
        assert_eq!(fields(&view, cx).0, "tw");
        assert_eq!(selections(&view, cx), [[1, 5, 1, 7]]);
        cx.simulate_keystrokes("enter");
        assert_eq!(selections(&view, cx), [[2, 1, 2, 3]]);
        cx.simulate_keystrokes("shift-enter");
        assert_eq!(selections(&view, cx), [[1, 5, 1, 7]]);
        // The text box handles the keys of the text.
        cx.simulate_keystrokes("backspace backspace");
        cx.simulate_input("one");
        cx.simulate_keystrokes("f3 f3");
        assert_eq!(selections(&view, cx), [[3, 1, 3, 4]]);
        assert_eq!(text(&view, cx), "one two\ntwo one\none");
        cx.simulate_keystrokes("escape");
        assert!(label(cx).is_none());
        // The keyboard is back in the text.
        cx.simulate_input("x");
        assert_eq!(text(&view, cx), "one two\ntwo one\nx");
    }

    #[gpui::test]
    fn without_find_on_type_enter_searches(cx: &mut TestAppContext) {
        let (view, cx) = open("a b b", cx);
        cx.update(|_, cx| {
            view.update(cx, |view, cx| {
                let mut options = view.editor.options().clone();
                options.find.find_on_type = false;
                view.set_options(options, cx);
            })
        });
        cx.simulate_keystrokes("ctrl-f");
        cx.simulate_input("b");
        assert_eq!(selections(&view, cx), [[1, 1, 1, 1]]);
        // Enter searches, which selects the first match, and then goes to the next, as in VS Code.
        cx.simulate_keystrokes("enter");
        assert_eq!(selections(&view, cx), [[1, 5, 1, 6]]);
    }

    #[gpui::test]
    fn without_find_on_type_other_commands_keep_what_was_typed(cx: &mut TestAppContext) {
        let (view, cx) = open("foo bar foo", cx);
        cx.update(|_, cx| {
            view.update(cx, |view, cx| {
                let mut options = view.editor.options().clone();
                options.find.find_on_type = false;
                view.set_options(options, cx);
            })
        });
        // Ctrl+F takes `foo` from the cursor; then `bar` is typed over it.
        cx.simulate_keystrokes("ctrl-f");
        cx.simulate_keystrokes("ctrl-a");
        cx.simulate_input("bar");
        // As in VS Code, Shift+Enter and Alt+C search for the old string, and the input keeps `bar`.
        cx.simulate_keystrokes("shift-enter alt-c");
        assert_eq!(fields(&view, cx).0, "bar");
        // Enter searches for it.
        cx.simulate_keystrokes("enter");
        assert_eq!(selections(&view, cx), [[1, 5, 1, 8]]);
    }

    #[gpui::test]
    fn ctrl_h_replaces(cx: &mut TestAppContext) {
        let (view, cx) = open("a-b a-b\nA-B", cx);
        cx.simulate_keystrokes("ctrl-h");
        cx.simulate_input("a-b");
        cx.simulate_keystrokes("tab");
        cx.simulate_input("c");
        assert_eq!(fields(&view, cx), ("a-b".into(), "c".into()));
        let widget = label(cx).unwrap();
        assert_eq!(widget.size.height, px(2.0 * ROW_HEIGHT + 1.0));
        // Enter in the replace input replaces the current match and goes to the next.
        cx.simulate_keystrokes("enter");
        assert_eq!(text(&view, cx), "c a-b\nA-B");
        cx.simulate_keystrokes("ctrl-alt-enter");
        assert_eq!(text(&view, cx), "c c\nc");
        // In the input, Ctrl+Z is for the input.
        cx.simulate_keystrokes("ctrl-z");
        assert_eq!(fields(&view, cx), ("a-b".into(), "".into()));
        assert_eq!(text(&view, cx), "c c\nc");
        cx.simulate_keystrokes("escape ctrl-z");
        assert_eq!(text(&view, cx), "c a-b\nA-B");
        // Alt+C: only the same case.
        cx.simulate_keystrokes("ctrl-h");
        cx.simulate_input("c");
        cx.simulate_keystrokes("alt-c ctrl-alt-enter");
        assert_eq!(text(&view, cx), "c c\nA-B");
    }

    #[gpui::test]
    fn alt_enter_selects_every_match_for_typing(cx: &mut TestAppContext) {
        let (view, cx) = open("ab\nab\nab", cx);
        cx.simulate_keystrokes("ctrl-f");
        cx.simulate_input("b");
        cx.simulate_keystrokes("alt-enter");
        assert_eq!(
            selections(&view, cx),
            [[1, 2, 1, 3], [2, 2, 2, 3], [3, 2, 3, 3]]
        );
        cx.simulate_input("x");
        assert_eq!(text(&view, cx), "ax\nax\nax");
    }

    #[gpui::test]
    fn a_regex_in_the_widget_selects_with_ctrl_shift_l(cx: &mut TestAppContext) {
        let (view, cx) = open("something\nsomeething\nnothing", cx);
        cx.simulate_keystrokes("ctrl-f alt-r");
        cx.simulate_input("some+thing");
        cx.simulate_keystrokes("ctrl-shift-l");
        assert_eq!(selections(&view, cx), [[1, 1, 1, 10], [2, 1, 2, 11]]);
    }

    #[gpui::test]
    fn the_buttons_run_their_commands(cx: &mut TestAppContext) {
        let (view, cx) = open("a x x", cx);
        cx.simulate_keystrokes("ctrl-f");
        cx.simulate_input("x");
        assert_eq!(selections(&view, cx), [[1, 3, 1, 4]]);
        let click = |cx: &mut VisualTestContext, name: &'static str| {
            let bounds = cx.debug_bounds(name).expect(name);
            cx.simulate_click(bounds.center(), Modifiers::default());
        };
        click(cx, "find-next");
        assert_eq!(selections(&view, cx), [[1, 5, 1, 6]]);
        click(cx, "find-whole-word");
        assert!(cx.update(|_, cx| view.read(cx).editor.find_state().whole_word));
        click(cx, "find-close");
        assert!(label(cx).is_none());
    }

    #[gpui::test]
    fn clicks_in_the_widget_do_not_reach_the_text(cx: &mut TestAppContext) {
        let (view, cx) = open(&"word ".repeat(100).repeat(3), cx);
        cx.simulate_keystrokes("ctrl-home ctrl-right ctrl-f");
        let widget = label(cx).unwrap();
        cx.simulate_click(
            widget.origin + point(px(300.0), px(30.0)),
            Modifiers::default(),
        );
        assert_eq!(selections(&view, cx), [[1, 5, 1, 5]]);
    }

    #[gpui::test]
    fn matches_and_the_scope_are_painted(cx: &mut TestAppContext) {
        let (view, cx) = open("a\nb a\nc", cx);
        cx.update(|_, cx| {
            view.update(cx, |view, _| {
                let selection = Selection::new(Position::new(1, 1), Position::new(2, 4));
                view.editor.set_selections(&[selection]);
            })
        });
        cx.simulate_keystrokes("ctrl-f alt-l");
        cx.simulate_input("a");
        let state = cx.update(|_, cx| view.read(cx).editor.find_state().clone());
        assert_eq!((state.matches_position, state.matches_count), (1, 2));
        let label = cx.debug_bounds("find-matches").unwrap();
        assert!(label.size.width >= px(MATCHES_WIDTH));
    }

    #[test]
    fn the_count_says_where_the_match_is() {
        assert_eq!(matches_label(0, 0), "No results");
        assert_eq!(matches_label(0, 3), "? of 3");
        assert_eq!(matches_label(2, 3), "2 of 3");
        assert_eq!(matches_label(1, MATCHES_LIMIT), "1 of 19999+");
    }
}
