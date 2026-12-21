//! The quick pick in the window: one at a time, what it is for, and where the keyboard goes when
//! it closes. As VS Code's `quickInputController.ts`, it hides when the keyboard goes elsewhere.

use crate::editors::part::{DocId, GroupId};
use gpui::{
    AnyElement, AppContext, Context, Entity, FocusHandle, IntoElement, Subscription, Task, Window,
};

use crate::goto_line::ViewState;
use crate::quick_pick::{self, CLOSE_DURATION, QuickEvent, QuickItem, QuickPick};
use crate::shell::Shell;

/// What the open pick is for.
pub enum Purpose {
    /// Go to Line, and the view to give back on Escape.
    GoToLine(ViewState),
    /// The end of line item.
    Eol,
    /// The indentation item, and the tab size it asks next: with spaces, tabs, or the display
    /// size alone.
    Indentation,
    TabSize(Option<bool>),
    /// The encoding item: reopen or save, then the encodings with these keys.
    EncodingAction,
    /// The language item, and the ids of its rows: `None` for Auto Detect.
    Language(Vec<Option<&'static str>>),
    Encoding {
        reopen: bool,
        keys: Vec<&'static str>,
    },
    /// An editor picker, and the group and editor of each row.
    Editors(Vec<(GroupId, DocId)>),
}

pub struct QuickInput {
    pub pick: Entity<QuickPick>,
    pub purpose: Purpose,
    /// Where the keyboard was.
    pub return_focus: Option<FocusHandle>,
    _events: Subscription,
}

/// A pick that fades out, and the wait until it is gone.
pub struct Closing {
    pub pick: Entity<QuickPick>,
    _done: Task<()>,
}

impl Shell {
    /// Opens a pick in place of one that is open, with the keyboard in its box.
    pub fn open_quick_pick(
        &mut self,
        placeholder: &str,
        items: Vec<QuickItem>,
        purpose: Purpose,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<QuickPick> {
        let return_focus = match self.quick_input.take() {
            Some(input) => {
                // The pick it replaces is cancelled: what it showed is taken back.
                self.take_back_preview(&input, cx);
                input.return_focus
            }
            None => window.focused(cx),
        };
        self.quick_opened += 1;
        let id = self.quick_opened;
        let pick = cx.new(|cx| QuickPick::new(placeholder, items, id, cx));
        let events = cx.subscribe_in(&pick, window, |shell, _, event, window, cx| {
            shell.quick_event(event, window, cx);
        });
        pick.update(cx, |pick, cx| pick.focus(window, cx));
        self.quick_input = Some(QuickInput {
            pick: pick.clone(),
            purpose,
            return_focus,
            _events: events,
        });
        cx.notify();
        pick
    }

    fn quick_event(&mut self, event: &QuickEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(input) = &self.quick_input else {
            return;
        };
        match (event, &input.purpose) {
            (QuickEvent::Changed(text), Purpose::GoToLine(_)) => {
                let text = text.clone();
                self.go_to_line_changed(&text, cx);
            }
            (QuickEvent::Accepted(..), Purpose::GoToLine(_)) => {
                self.go_to_line_accepted(window, cx)
            }
            (
                QuickEvent::Accepted(Some(index), _),
                Purpose::EncodingAction | Purpose::Encoding { .. },
            ) => {
                let index = *index;
                self.encoding_pick_accepted(index, window, cx);
            }
            (QuickEvent::Accepted(Some(index), accept), Purpose::Editors(editors)) => {
                if let Some(editor) = editors.get(*index).copied() {
                    if accept.background {
                        self.editor_picked_in_background(editor, window, cx);
                    } else {
                        self.editor_picked(editor, window, cx);
                    }
                }
            }
            (QuickEvent::Button(item), Purpose::Editors(editors)) => {
                if let Some(editor) = editors.get(*item).copied() {
                    self.editor_row_closed(editor, window, cx);
                }
            }
            (QuickEvent::Accepted(Some(index), _), Purpose::Language(_)) => {
                let index = *index;
                self.language_pick_accepted(index, window, cx);
            }
            (QuickEvent::Accepted(Some(index), _), _) => {
                let index = *index;
                self.status_pick_accepted(index, window, cx);
            }
            (QuickEvent::Accepted(None, _) | QuickEvent::Changed(_) | QuickEvent::Button(_), _) => {
            }
            (QuickEvent::Hidden, _) => self.close_quick_pick(true, window, cx),
        }
    }

    /// Closes the pick. `cancelled`: Escape, or the keyboard went elsewhere; what it showed is
    /// taken back. The keyboard goes back where it was, unless it already went elsewhere.
    pub fn close_quick_pick(
        &mut self,
        cancelled: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(input) = self.quick_input.take() else {
            return;
        };
        if cancelled {
            self.take_back_preview(&input, cx);
        }
        let had_focus = input.pick.read(cx).field.read(cx).is_focused(window);
        if had_focus && let Some(focus) = &input.return_focus {
            window.focus(focus, cx);
        }
        let done = cx.spawn(async move |shell, cx| {
            cx.background_executor().timer(CLOSE_DURATION).await;
            let _ = shell.update(cx, |shell, cx| {
                shell.quick_closing = None;
                cx.notify();
            });
        });
        self.quick_closing = Some(Closing {
            pick: input.pick,
            _done: done,
        });
        cx.notify();
    }

    /// What a cancelled pick showed in the editor goes away.
    fn take_back_preview(&self, input: &QuickInput, cx: &mut Context<Self>) {
        if let Purpose::GoToLine(state) = &input.purpose
            && let Some(view) = self.active_view()
        {
            view.update(cx, |view, cx| view.end_preview(state, cx));
        }
    }

    /// The open pick, and the one that fades out.
    pub(crate) fn render_quick_pick(&self, cx: &Context<Self>) -> Vec<AnyElement> {
        let closing = self.quick_closing.as_ref().map(|closing| {
            let id = closing.pick.read(cx).id;
            quick_pick::animated(closing.pick.clone(), id, true).into_any_element()
        });
        let open = self.quick_input.as_ref().map(|input| {
            let id = input.pick.read(cx).id;
            quick_pick::animated(input.pick.clone(), id, false).into_any_element()
        });
        closing.into_iter().chain(open).collect()
    }
}
