//! The Search view in the side bar: VS Code 1.150.0's `searchView.ts` and `searchWidget.ts`
//! (`src/vs/workbench/contrib/search/browser/`, MIT, Copyright (c) Microsoft Corporation), and
//! the commands that open it: `workbench.view.search`, `workbench.action.findInFiles`
//! (Ctrl+Shift+F) and `workbench.action.replaceInFiles` (Ctrl+Shift+H). Sizes from
//! `media/searchview.css`: the widget 2 px from the left and 12 px from the right with 6 px above
//! and below, the button that shows the replace input 16 px wide at the left, the inputs 18 px
//! in, the replace input 6 px below the search input. Its results are [`results::SearchResults`].

pub mod history;
// The view shows the results from the results tree on; until then they are only tested.
#[allow(dead_code)]
pub mod results;

use gpui::{
    App, Context, Entity, FocusHandle, Focusable, InteractiveElement, IntoElement, ParentElement,
    Render, StatefulInteractiveElement, Styled, Window, div, prelude::*, px, rgba, svg,
};
use state::SideBarView;

use crate::active_theme;
use crate::icons;
use crate::shell::Shell;
use crate::text_field::TextField;

const TITLE_HEIGHT: f32 = 35.0;
const TITLE_PADDING: f32 = 20.0;
const SMALL_FONT: f32 = 11.0;
/// `.search-widgets-container`.
const WIDGET_LEFT: f32 = 2.0;
const WIDGET_RIGHT: f32 = 12.0;
const WIDGET_PADDING: f32 = 6.0;
/// `.toggle-replace-button`, and the inputs to its right.
const TOGGLE_REPLACE_WIDTH: f32 = 16.0;
const INPUT_LEFT: f32 = 18.0;
const INPUT_HEIGHT: f32 = 26.0;
const REPLACE_GAP: f32 = 6.0;
const CHEVRON_SIZE: f32 = 16.0;

/// The Search view.
pub struct SearchView {
    focus: FocusHandle,
    /// The search input, and the replace input below it.
    pub query: Entity<TextField>,
    pub replace: Entity<TextField>,
    /// The replace input shows.
    pub replace_shown: bool,
    /// The search input is a regular expression: text put in it from the editor is escaped.
    pub is_regex: bool,
}

impl SearchView {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let query = cx.new(|cx| TextField::new("Search", "searchInputBoxFocus", cx));
        let replace = cx.new(|cx| TextField::new("Replace", "replaceInputBoxFocus", cx));
        Self {
            focus: cx.focus_handle(),
            query,
            replace,
            replace_shown: false,
            is_regex: false,
        }
    }

    /// `searchWidget.toggleReplace(show)`: shows or hides the replace input, or switches it.
    pub fn toggle_replace(&mut self, show: Option<bool>, cx: &mut Context<Self>) {
        self.replace_shown = show.unwrap_or(!self.replace_shown);
        cx.notify();
    }

    /// Puts text from the editor in the search input, escaped for a regular expression.
    pub fn set_query(&mut self, text: &str, cx: &mut Context<Self>) {
        let text = if self.is_regex {
            search::query::escape_regex(text)
        } else {
            text.to_owned()
        };
        self.query.update(cx, |field, cx| field.set_text(&text, cx));
    }

    /// `searchWidget.focus(select, focusReplace)`: the replace input takes the keyboard when it
    /// shows and `focus_replace`; the text is selected.
    pub fn focus_input(
        &mut self,
        focus_replace: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let field = if focus_replace && self.replace_shown {
            &self.replace
        } else {
            &self.query
        };
        field.update(cx, |field, cx| field.focus_and_select(window, cx));
    }
}

impl Focusable for SearchView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for SearchView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = active_theme::colors(cx);
        let title = div()
            .flex_none()
            .h(px(TITLE_HEIGHT))
            .pl(px(TITLE_PADDING))
            .flex()
            .items_center()
            .text_size(px(SMALL_FONT))
            .text_color(rgba(colors.side_bar_title_fg))
            .child("SEARCH");
        let input = |name: &'static str, field: &Entity<TextField>| {
            let border = if field.read(cx).is_focused(window) {
                colors.focus_border
            } else {
                colors.input_border
            };
            div()
                .debug_selector(move || name.into())
                .flex_none()
                .flex()
                .items_center()
                .ml(px(INPUT_LEFT))
                .h(px(INPUT_HEIGHT))
                .pl(px(4.0))
                .pr(px(2.0))
                .rounded(px(2.0))
                .bg(rgba(colors.input_bg))
                .border_1()
                .border_color(rgba(border))
                .child(field.clone())
        };
        let chevron = if self.replace_shown {
            icons::CHEVRON_DOWN
        } else {
            icons::CHEVRON_RIGHT
        };
        let toggle_replace = div()
            .id("search-toggle-replace")
            .debug_selector(|| "search-toggle-replace".into())
            .absolute()
            .left_0()
            .top(px(WIDGET_PADDING))
            .bottom(px(WIDGET_PADDING))
            .w(px(TOGGLE_REPLACE_WIDTH))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(3.0))
            .hover(move |style| style.bg(rgba(colors.toolbar_hover)))
            .on_click(cx.listener(|view, _, _, cx| view.toggle_replace(None, cx)))
            .child(
                svg()
                    .data(chevron.as_bytes())
                    .size(px(CHEVRON_SIZE))
                    .text_color(rgba(colors.icon)),
            );
        let widget = div()
            .relative()
            .flex_none()
            .flex()
            .flex_col()
            .ml(px(WIDGET_LEFT))
            .mr(px(WIDGET_RIGHT))
            .py(px(WIDGET_PADDING))
            .gap(px(REPLACE_GAP))
            .child(toggle_replace)
            .child(input("search-input", &self.query))
            .when(self.replace_shown, |widget| {
                widget.child(input("search-replace-input", &self.replace))
            });
        div()
            .debug_selector(|| "search-view".into())
            .key_context("searchViewletFocus")
            .track_focus(&self.focus)
            .size_full()
            .flex()
            .flex_col()
            .child(title)
            .child(widget)
    }
}

/// The commands that open the Search view.
impl Shell {
    /// `workbench.view.search`: shows the Search view and puts the keyboard in its search input.
    pub fn show_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.show_side_bar_view(SideBarView::Search, cx);
        self.search_view
            .update(cx, |view, cx| view.focus_input(false, window, cx));
    }

    /// `workbench.action.findInFiles` (Ctrl+Shift+F).
    pub fn find_in_files(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.find_or_replace_in_files(false, window, cx);
    }

    /// `workbench.action.replaceInFiles` (Ctrl+Shift+H).
    pub fn replace_in_files(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.find_or_replace_in_files(true, window, cx);
    }

    /// `findOrReplaceInFiles`: shows the Search view with the replace input shown or hidden, and
    /// the text selected in the editor in its search input; the word at the cursor too when
    /// finding and `search.seedWithNearestWord` is on. With text put there, Replace in Files puts
    /// the keyboard in the replace input.
    fn find_or_replace_in_files(
        &mut self,
        replace: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let seed = self.search_seed(!replace, window, cx);
        self.show_side_bar_view(SideBarView::Search, cx);
        self.search_view.update(cx, |view, cx| {
            view.toggle_replace(Some(replace), cx);
            if let Some(text) = &seed {
                view.set_query(text, cx);
            }
            view.focus_input(seed.is_some(), window, cx);
        });
    }

    /// `getSearchTextFromEditor`: nothing while the keyboard is in the Search view.
    fn search_seed(&self, allow_word: bool, window: &Window, cx: &App) -> Option<String> {
        if self
            .search_view
            .focus_handle(cx)
            .contains_focused(window, cx)
        {
            return None;
        }
        let allow_word = allow_word && self.settings.search.seed_with_nearest_word;
        self.active_view()?.read(cx).editor.search_seed(allow_word)
    }

    /// A click on the Search item: hides the side bar while it shows the Search view.
    pub fn click_search_item(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.layout.side_bar_hidden && self.layout.side_bar_view == SideBarView::Search {
            self.toggle_side_bar(window, cx);
        } else {
            self.show_search(window, cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;
    use std::sync::Arc;

    use gpui::{Modifiers, TestAppContext, VisualTestContext, px, size};
    use state::StateStore;

    use super::*;
    use crate::keymap;

    fn start(
        cx: &mut TestAppContext,
        store: Option<Rc<StateStore>>,
    ) -> (Entity<Shell>, &mut VisualTestContext) {
        cx.update(keymap::install);
        let (shell, cx) = cx.add_window_view(|window, cx| {
            Shell::new(Arc::new(backend::LocalBackend), store, window, cx)
        });
        cx.simulate_resize(size(px(1200.0), px(800.0)));
        cx.run_until_parked();
        (shell, cx)
    }

    fn run(shell: &Entity<Shell>, id: &str, cx: &mut VisualTestContext) {
        cx.update(|window, cx| shell.update(cx, |shell, cx| shell.run(id, window, cx)));
        cx.run_until_parked();
    }

    fn click(name: &'static str, cx: &mut VisualTestContext) {
        let bounds = cx
            .debug_bounds(name)
            .unwrap_or_else(|| panic!("no element {name}"));
        cx.simulate_click(bounds.center(), Modifiers::none());
        cx.run_until_parked();
    }

    fn shown(name: &'static str, cx: &mut VisualTestContext) -> bool {
        cx.debug_bounds(name).is_some()
    }

    /// The search input's text, and whether the search input and the replace input have the
    /// keyboard.
    fn inputs(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> (String, bool, bool) {
        cx.update(|window, cx| {
            let view = shell.read(cx).search_view.read(cx);
            (
                view.query.read(cx).text(),
                view.query.read(cx).is_focused(window),
                view.replace.read(cx).is_focused(window),
            )
        })
    }

    /// A new file with `text` typed in it.
    fn type_file(shell: &Entity<Shell>, text: &str, cx: &mut VisualTestContext) {
        run(shell, "workbench.action.files.newUntitledFile", cx);
        cx.simulate_input(text);
        cx.run_until_parked();
    }

    #[gpui::test]
    fn the_search_item_is_below_the_explorer_item(cx: &mut TestAppContext) {
        let (_shell, cx) = start(cx, None);
        let search = cx.debug_bounds("activity-search").unwrap();
        assert_eq!(search.origin.y, px(35.0 + 48.0));
        assert_eq!(search.size, size(px(48.0), px(48.0)));
        assert!(!shown("activity-search-indicator", cx));
    }

    #[gpui::test]
    fn the_search_item_shows_the_search_view_and_hides_it(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx, None);
        click("activity-search", cx);
        assert!(shown("search-view", cx));
        assert!(shown("activity-search-indicator", cx));
        assert!(!shown("activity-explorer-indicator", cx));
        assert!(inputs(&shell, cx).1);
        click("activity-search", cx);
        assert!(!shown("side-bar", cx));
        click("activity-search", cx);
        assert!(shown("search-view", cx));
        // The Explorer item switches back without hiding the side bar.
        click("activity-explorer", cx);
        assert!(shown("side-bar", cx));
        assert!(!shown("search-view", cx));
        assert!(shown("activity-explorer-indicator", cx));
    }

    #[gpui::test]
    fn ctrl_shift_f_puts_the_selected_text_in_the_search_input(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx, None);
        type_file(&shell, "let pizza = 1;", cx);
        cx.simulate_keystrokes("shift-home");
        cx.simulate_keystrokes("ctrl-shift-f");
        cx.run_until_parked();
        assert!(shown("search-view", cx));
        assert!(!shown("search-replace-input", cx));
        assert_eq!(inputs(&shell, cx), ("let pizza = 1;".into(), true, false));
        // Again from the Search view, it keeps what is there.
        cx.simulate_keystrokes("ctrl-shift-f");
        cx.run_until_parked();
        assert_eq!(inputs(&shell, cx).0, "let pizza = 1;");
    }

    #[gpui::test]
    fn the_word_at_the_cursor_only_with_seed_with_nearest_word(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx, None);
        type_file(&shell, "let pizza", cx);
        run(&shell, "workbench.action.findInFiles", cx);
        assert_eq!(inputs(&shell, cx).0, "");
        cx.update(|_, cx| {
            shell.update(cx, |shell, _| {
                shell.settings.search.seed_with_nearest_word = true
            })
        });
        cx.update(|window, cx| shell.update(cx, |shell, cx| shell.focus_editor(window, cx)));
        run(&shell, "workbench.action.findInFiles", cx);
        assert_eq!(inputs(&shell, cx).0, "pizza");
        // Replace in Files takes only a selection.
        cx.update(|window, cx| shell.update(cx, |shell, cx| shell.focus_editor(window, cx)));
        cx.update(|_, cx| {
            shell.update(cx, |shell, cx| {
                shell
                    .search_view
                    .update(cx, |view, cx| view.set_query("", cx))
            })
        });
        run(&shell, "workbench.action.replaceInFiles", cx);
        assert_eq!(inputs(&shell, cx), (String::new(), true, false));
    }

    #[gpui::test]
    fn ctrl_shift_h_shows_the_replace_input(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx, None);
        type_file(&shell, "foo bar", cx);
        cx.simulate_keystrokes("ctrl-shift-h");
        cx.run_until_parked();
        assert!(shown("search-replace-input", cx));
        assert_eq!(inputs(&shell, cx), (String::new(), true, false));
        // With text from the editor, the replace input takes the keyboard.
        cx.update(|window, cx| shell.update(cx, |shell, cx| shell.focus_editor(window, cx)));
        cx.simulate_keystrokes("shift-home");
        cx.simulate_keystrokes("ctrl-shift-h");
        cx.run_until_parked();
        assert_eq!(inputs(&shell, cx), ("foo bar".into(), false, true));
        // Find in Files hides it again.
        cx.simulate_keystrokes("ctrl-shift-f");
        cx.run_until_parked();
        assert!(!shown("search-replace-input", cx));
    }

    #[gpui::test]
    fn a_regular_expression_gets_the_text_escaped(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx, None);
        type_file(&shell, "a.b(c)", cx);
        cx.simulate_keystrokes("shift-home");
        cx.update(|_, cx| {
            shell.update(cx, |shell, cx| {
                shell.search_view.update(cx, |view, _| view.is_regex = true)
            })
        });
        run(&shell, "workbench.action.findInFiles", cx);
        assert_eq!(inputs(&shell, cx).0, r"a\.b\(c\)");
    }

    #[gpui::test]
    fn the_button_at_the_left_shows_and_hides_the_replace_input(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx, None);
        run(&shell, "workbench.view.search", cx);
        let button = cx.debug_bounds("search-toggle-replace").unwrap();
        let input = cx.debug_bounds("search-input").unwrap();
        assert_eq!(button.size.width, px(16.0));
        assert_eq!(input.origin.x - button.origin.x, px(18.0));
        click("search-toggle-replace", cx);
        let replace = cx.debug_bounds("search-replace-input").unwrap();
        assert_eq!(replace.origin.y, input.origin.y + px(26.0 + 6.0));
        click("search-toggle-replace", cx);
        assert!(!shown("search-replace-input", cx));
    }

    #[gpui::test]
    fn ctrl_b_and_ctrl_0_bring_back_the_search_view(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx, None);
        run(&shell, "workbench.view.search", cx);
        cx.simulate_keystrokes("ctrl-b");
        cx.run_until_parked();
        assert!(!shown("side-bar", cx));
        cx.simulate_keystrokes("ctrl-b");
        cx.run_until_parked();
        assert!(shown("search-view", cx));
        assert!(inputs(&shell, cx).1);
        run(&shell, "workbench.action.toggleSidebarVisibility", cx);
        cx.simulate_keystrokes("ctrl-0");
        cx.run_until_parked();
        assert!(shown("search-view", cx));
        cx.simulate_keystrokes("ctrl-shift-e");
        cx.run_until_parked();
        assert!(!shown("search-view", cx));
    }

    #[gpui::test]
    fn the_search_view_shows_again_after_a_restart(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let store = Rc::new(StateStore::open(dir.path()).unwrap());
        let (shell, window) = start(cx, Some(store.clone()));
        run(&shell, "workbench.view.search", window);
        assert_eq!(
            store.load_layout().unwrap().side_bar_view,
            SideBarView::Search
        );
        let (_shell, window) = start(cx, Some(store));
        assert!(shown("search-view", window));
    }

    /// The view, its events counted.
    fn events(
        shell: &Entity<Shell>,
        cx: &mut VisualTestContext,
    ) -> Rc<std::cell::RefCell<Vec<SearchViewEvent>>> {
        let seen = Rc::new(std::cell::RefCell::new(Vec::new()));
        let record = seen.clone();
        cx.update(|_, cx| {
            let view = shell.read(cx).search_view.clone();
            cx.subscribe(&view, move |_, event: &SearchViewEvent, _| {
                record.borrow_mut().push(*event);
            })
            .detach();
        });
        seen
    }

    fn view<R>(
        shell: &Entity<Shell>,
        cx: &mut VisualTestContext,
        read: impl FnOnce(&SearchView, &Window, &App) -> R,
    ) -> R {
        cx.update(|window, cx| read(shell.read(cx).search_view.read(cx), window, cx))
    }

    #[gpui::test]
    fn alt_keys_and_the_toggles_change_the_query(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx, None);
        run(&shell, "workbench.view.search", cx);
        let seen = events(&shell, cx);
        cx.simulate_input("Foo");
        cx.run_until_parked();
        assert_eq!(seen.borrow().len(), 3);
        let alt = Modifiers {
            alt: true,
            ..Modifiers::none()
        };
        cx.simulate_modifiers_change(alt);
        cx.simulate_keystrokes("alt-c alt-w alt-r");
        cx.simulate_modifiers_change(Modifiers::none());
        cx.run_until_parked();
        let query = view(&shell, cx, |view, _, cx| view.text_query(true, cx));
        assert!(query.is_case_sensitive && query.is_word_match && query.is_regex);
        assert!(shown("search-match-case", cx));
        click("search-match-case", cx);
        // Smart case: a query with capitals matches case.
        let query = view(&shell, cx, |view, _, cx| view.text_query(true, cx));
        assert!(query.is_case_sensitive);
        let query = view(&shell, cx, |view, _, cx| view.text_query(false, cx));
        assert!(!query.is_case_sensitive);
        // Preserve Case changes only the replacements.
        cx.simulate_modifiers_change(alt);
        cx.simulate_keystrokes("alt-p");
        cx.simulate_modifiers_change(Modifiers::none());
        cx.run_until_parked();
        assert!(view(&shell, cx, |view, _, _| view.preserve_case));
        use SearchViewEvent::{QueryChanged, ReplaceChanged};
        assert_eq!(
            seen.borrow()[3..],
            [
                QueryChanged,
                QueryChanged,
                QueryChanged,
                QueryChanged,
                ReplaceChanged
            ]
        );
    }

    #[gpui::test]
    fn ctrl_shift_j_shows_the_files_to_include_and_exclude(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx, None);
        run(&shell, "workbench.view.search", cx);
        assert!(!shown("search-includes", cx));
        let details = cx.debug_bounds("search-details").unwrap();
        assert_eq!(details.size.height, px(13.0));
        let more = cx.debug_bounds("search-toggle-details").unwrap();
        assert_eq!(more.size, size(px(25.0), px(16.0)));
        assert_eq!(
            more.origin.x + more.size.width,
            details.origin.x + details.size.width + px(2.0)
        );
        cx.simulate_keystrokes("ctrl-shift-j");
        cx.run_until_parked();
        let includes = cx.debug_bounds("search-includes").unwrap();
        let excludes = cx.debug_bounds("search-excludes").unwrap();
        assert_eq!(includes.size.height, px(25.0));
        assert_eq!(includes.origin.x, details.origin.x);
        assert!(excludes.origin.y > includes.origin.y + px(25.0));
        assert!(view(&shell, cx, |view, _, _| view.use_excludes));
        click("search-use-excludes", cx);
        click("search-only-open-editors", cx);
        assert!(view(&shell, cx, |view, _, _| !view.use_excludes
            && view.only_open_editors));
        click("search-toggle-details", cx);
        assert!(!shown("search-includes", cx));
    }

    #[gpui::test]
    fn ctrl_down_and_ctrl_up_go_through_the_inputs_that_show(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx, None);
        run(&shell, "workbench.action.replaceInFiles", cx);
        run(&shell, "workbench.action.search.toggleQueryDetails", cx);
        let focused = |cx: &mut VisualTestContext| {
            view(&shell, cx, |view, window, cx| {
                view.focused_input(window, cx)
            })
        };
        assert_eq!(focused(cx), Some(SearchInput::Query));
        for expected in [
            SearchInput::Replace,
            SearchInput::Includes,
            SearchInput::Excludes,
            SearchInput::Excludes,
        ] {
            cx.simulate_keystrokes("ctrl-down");
            cx.run_until_parked();
            assert_eq!(focused(cx), Some(expected));
        }
        cx.simulate_keystrokes("ctrl-up ctrl-up");
        cx.run_until_parked();
        assert_eq!(focused(cx), Some(SearchInput::Replace));
        // Escape in the replace input hides it.
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        assert!(!shown("search-replace-input", cx));
        assert_eq!(focused(cx), Some(SearchInput::Query));
    }

    #[gpui::test]
    fn up_and_down_go_through_what_was_searched(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx, None);
        run(&shell, "workbench.view.search", cx);
        for text in ["one", "two"] {
            cx.update(|_, cx| {
                shell.update(cx, |shell, cx| {
                    shell.search_view.update(cx, |view, cx| {
                        view.set_input(SearchInput::Query, text, cx);
                        view.add_to_history(cx);
                    })
                })
            });
        }
        cx.update(|_, cx| {
            shell.update(cx, |shell, cx| {
                shell.search_view.update(cx, |view, cx| {
                    view.set_input(SearchInput::Query, "", cx);
                })
            })
        });
        cx.simulate_input("thr");
        cx.simulate_keystrokes("up");
        cx.run_until_parked();
        assert_eq!(inputs(&shell, cx).0, "two");
        cx.simulate_keystrokes("up up");
        cx.run_until_parked();
        assert_eq!(inputs(&shell, cx).0, "one");
        cx.simulate_keystrokes("down down");
        cx.run_until_parked();
        assert_eq!(inputs(&shell, cx).0, "thr");
        // Typing goes on at the end.
        cx.simulate_input("ee");
        cx.run_until_parked();
        assert_eq!(inputs(&shell, cx).0, "three");
    }

    #[gpui::test]
    fn replace_all_is_enabled_only_with_results(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx, None);
        run(&shell, "workbench.action.replaceInFiles", cx);
        let seen = events(&shell, cx);
        let input = cx.debug_bounds("search-replace-input").unwrap();
        let button = cx.debug_bounds("search-replace-all").unwrap();
        assert_eq!(button.origin.x, input.origin.x + input.size.width + px(4.0));
        click("search-replace-all", cx);
        assert!(seen.borrow().is_empty());
        cx.update(|_, cx| {
            shell.update(cx, |shell, cx| {
                shell
                    .search_view
                    .update(cx, |view, cx| view.set_has_results(true, cx))
            })
        });
        click("search-replace-all", cx);
        assert_eq!(*seen.borrow(), [SearchViewEvent::ReplaceAll]);
    }
}
