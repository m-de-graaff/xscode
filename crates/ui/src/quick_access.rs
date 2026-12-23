//! The quick pick in the window: one at a time, what it is for, and where the keyboard goes when
//! it closes. As VS Code's `quickInputController.ts`, it hides when the keyboard goes elsewhere.
//! Quick access is one pick whose text picks what fills it, as VS Code 1.150.0's
//! `quickAccess.ts` (`src/vs/platform/quickinput/browser/`, MIT, Copyright (c) Microsoft
//! Corporation): typing another prefix switches the provider in the same pick.

pub mod providers;

use crate::editors::part::{DocId, GroupId};
use gpui::{
    AnyElement, AppContext, Context, Entity, FocusHandle, IntoElement, KeyContext, Subscription,
    Task, Window,
};

use crate::go_to_file::FileRow;
use crate::go_to_symbol::FlatSymbol;
use crate::goto_line::ViewState;
use crate::image_viewer::ImageViewer;
use crate::keymap;
use crate::open_recent::Recent;
use crate::quick_pick::{self, Accept, CLOSE_DURATION, QuickEvent, QuickItem, QuickPick};
use crate::quick_text_search::TextAccess;
use crate::shell::Shell;
use providers::{Provider, help_rows, provider_for};

/// Quick access: the provider the text picked, and the editor's view when it opened.
#[derive(Default)]
pub struct Access {
    pub provider: Option<Provider>,
    /// The view to give back when a provider that moves it is cancelled.
    pub restore: Option<ViewState>,
    /// Go to File's rows.
    pub files: Vec<FileRow>,
    /// Go to Symbol's symbols, once found, and the symbol of each row.
    pub symbols: Option<Vec<FlatSymbol>>,
    pub symbol_rows: Vec<usize>,
    pub symbols_task: Option<Task<()>>,
    /// What was true where the focus was before the pick took it, for the keys of commands.
    pub key_context: Vec<KeyContext>,
    /// The command palette's command of each row.
    pub commands: Vec<&'static str>,
    /// An editor provider's group and editor of each row.
    pub editors: Vec<(GroupId, DocId)>,
    /// `%`'s search and rows.
    pub text: Box<TextAccess>,
}

/// What the open pick is for.
pub enum Purpose {
    /// Quick access, with a provider for each prefix.
    QuickAccess(Access),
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
    /// The zoom item, and the image it is of.
    ImageZoom(Entity<ImageViewer>),
    /// File > Open Recent, and the folder or file of each row.
    Recent(Vec<Recent>),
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
            (QuickEvent::Changed(text), Purpose::QuickAccess(_)) => {
                let text = text.clone();
                self.quick_access_changed(&text, window, cx);
            }
            (QuickEvent::Accepted(index, accept), Purpose::QuickAccess(access)) => {
                let (index, accept) = (*index, *accept);
                match access.provider {
                    Some(Provider::Files) => {
                        if let Some(index) = index {
                            self.go_to_file_accepted(index, accept, window, cx);
                        }
                    }
                    Some(Provider::Line) => self.go_to_line_accepted(window, cx),
                    Some(Provider::Symbols) => {
                        if let Some(index) = index {
                            self.go_to_symbol_accepted(index, accept, false, window, cx);
                        }
                    }
                    Some(Provider::Commands) => {
                        if let Some(index) = index {
                            self.command_accepted(index, window, cx);
                        }
                    }
                    Some(provider) if provider.lists_editors() => {
                        if let Some(editor) = index.and_then(|index| access.editors.get(index)) {
                            let editor = *editor;
                            if accept.background {
                                self.editor_picked_in_background(editor, window, cx);
                            } else {
                                self.editor_picked(editor, window, cx);
                            }
                        }
                    }
                    Some(Provider::Views) => {
                        if let Some(index) = index {
                            self.view_accepted(index, window, cx);
                        }
                    }
                    Some(Provider::TextSearch) => {
                        if let Some(index) = index {
                            self.text_search_accepted(index, accept, window, cx);
                        }
                    }
                    Some(Provider::Help) => {
                        if let Some(row) = index.and_then(|index| help_rows().get(index).cloned()) {
                            self.quick_access(row.prefix, window, cx);
                        }
                    }
                    _ => {}
                }
            }
            (
                QuickEvent::Accepted(Some(index), _),
                Purpose::EncodingAction | Purpose::Encoding { .. },
            ) => {
                let index = *index;
                self.encoding_pick_accepted(index, window, cx);
            }
            (QuickEvent::Button(item, button), Purpose::QuickAccess(access))
                if access.provider == Some(Provider::Files) =>
            {
                let (item, button) = (*item, *button);
                self.go_to_file_button(item, button, window, cx);
            }
            (QuickEvent::Button(item, _), Purpose::QuickAccess(access))
                if access.provider == Some(Provider::Symbols) =>
            {
                let item = *item;
                self.go_to_symbol_accepted(item, Accept::default(), true, window, cx);
            }
            (QuickEvent::Button(item, _), Purpose::QuickAccess(access))
                if access.provider == Some(Provider::TextSearch) =>
            {
                let item = *item;
                self.text_search_button(item, window, cx);
            }
            (QuickEvent::Button(item, _), Purpose::QuickAccess(access))
                if access.provider == Some(Provider::Commands) =>
            {
                let item = *item;
                self.command_button(item, cx);
            }
            (QuickEvent::Active(item), Purpose::QuickAccess(access))
                if access.provider == Some(Provider::Symbols) =>
            {
                let item = *item;
                self.preview_symbol(item, cx);
            }
            (QuickEvent::Button(item, _), Purpose::QuickAccess(access))
                if access.provider.is_some_and(Provider::lists_editors) =>
            {
                if let Some(editor) = access.editors.get(*item).copied() {
                    self.editor_row_closed(editor, window, cx);
                }
            }
            (QuickEvent::Accepted(Some(index), _), Purpose::Recent(entries)) => {
                if let Some(entry) = entries.get(*index).cloned() {
                    self.recent_picked(entry, window, cx);
                }
            }
            (QuickEvent::Button(item, _), Purpose::Recent(_)) => {
                let item = *item;
                self.recent_button(item, cx);
            }
            (QuickEvent::Accepted(Some(index), _), Purpose::ImageZoom(_)) => {
                let index = *index;
                self.image_zoom_accepted(index, window, cx);
            }
            (QuickEvent::Accepted(Some(index), _), Purpose::Language(_)) => {
                let index = *index;
                self.language_pick_accepted(index, window, cx);
            }
            (QuickEvent::Accepted(Some(index), _), _) => {
                let index = *index;
                self.status_pick_accepted(index, window, cx);
            }
            (
                QuickEvent::Accepted(None, _)
                | QuickEvent::Changed(_)
                | QuickEvent::Button(..)
                | QuickEvent::Active(_),
                _,
            ) => {}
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
        if let Purpose::QuickAccess(access) = &input.purpose {
            self.take_back_access_preview(access, cx);
        }
    }

    fn take_back_access_preview(&self, access: &Access, cx: &mut Context<Self>) {
        if matches!(access.provider, Some(Provider::Line | Provider::Symbols))
            && let Some(state) = &access.restore
            && let Some(view) = self.active_view()
        {
            view.update(cx, |view, cx| view.end_preview(state, cx));
        }
    }

    /// `quickInputService.quickAccess.show(value)`: quick access with this text in its box, in
    /// the pick that is open if it is quick access.
    pub fn quick_access(&mut self, value: &str, window: &mut Window, cx: &mut Context<Self>) {
        let open = matches!(
            self.quick_input.as_ref().map(|input| &input.purpose),
            Some(Purpose::QuickAccess(_))
        );
        if !open {
            let restore = self.active_view().map(|view| view.read(cx).view_state());
            let access = Access {
                restore,
                key_context: window.context_stack(),
                ..Access::default()
            };
            self.open_quick_pick("", Vec::new(), Purpose::QuickAccess(access), window, cx);
        }
        if let Some(input) = &self.quick_input {
            input.pick.update(cx, |pick, cx| pick.set_value(value, cx));
        }
        self.quick_access_changed(value, window, cx);
    }

    /// The text changed: another prefix switches the provider, which then takes the text.
    pub(crate) fn quick_access_changed(
        &mut self,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let registration = provider_for(text);
        let provider = registration.map(|registration| registration.provider);
        let Some(input) = &mut self.quick_input else {
            return;
        };
        let pick = input.pick.clone();
        let Purpose::QuickAccess(access) = &mut input.purpose else {
            return;
        };
        if access.provider != provider {
            let key_context = access.key_context.clone();
            let old = Access {
                provider: access.provider,
                restore: access.restore.clone(),
                ..Access::default()
            };
            access.provider = provider;
            access.symbols = None;
            access.symbol_rows.clear();
            access.symbols_task = None;
            *access.text = TextAccess::default();
            self.take_back_access_preview(&old, cx);
            pick.update(cx, |pick, cx| {
                pick.set_placeholder(registration.map_or("", |r| r.placeholder), cx);
                pick.set_filter_prefix(registration.map_or("", |r| r.prefix), cx);
                pick.set_filtering(registration.is_none_or(|r| r.filters), cx);
                pick.set_match_description(false, cx);
                pick.set_context_keys(registration.map_or(&[], |r| r.context_keys), cx);
                pick.set_busy(false, cx);
                pick.set_items(Vec::new(), cx);
            });
            if provider == Some(Provider::Help) {
                let items = help_rows()
                    .into_iter()
                    .map(|row| {
                        let keys = row
                            .command
                            .and_then(|command| keymap::label_for(command, &key_context, cx));
                        QuickItem::new(row.label)
                            .with_description(row.description)
                            .with_keys(keys)
                    })
                    .collect();
                pick.update(cx, |pick, cx| pick.set_items(items, cx));
            }
            if provider == Some(Provider::Symbols) {
                self.go_to_symbol_opened(cx);
            }
            if let Some(provider) = provider.filter(|provider| provider.lists_editors()) {
                self.fill_editor_rows(provider, cx);
            }
        }
        let rest = registration.map_or(text, |r| &text[r.prefix.len()..]);
        match provider {
            Some(Provider::Files) => self.go_to_file_changed(rest, cx),
            Some(Provider::Line) => self.go_to_line_changed(rest, cx),
            Some(Provider::Symbols) => self.go_to_symbol_changed(rest, false, cx),
            Some(Provider::Commands) => self.commands_changed(rest, cx),
            Some(Provider::Views) => self.views_changed(rest, cx),
            Some(Provider::TextSearch) => self.text_search_changed(rest, cx),
            Some(Provider::Help) => {
                // `?:` is `:`: typing a provider's prefix after `?` goes to it.
                if let Some(other) = provider_for(rest)
                    && !other.prefix.is_empty()
                    && other.provider != Provider::Help
                {
                    self.quick_access(other.prefix, window, cx);
                }
            }
            _ => {}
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
