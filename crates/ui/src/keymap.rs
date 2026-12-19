//! Turns keys into commands, in place of GPUI's own keymap: that one ranks bindings by where they
//! are in the window, and VS Code by their order. Follows VS Code 1.150.0's
//! `src/vs/platform/keybinding/common/abstractKeybindingService.ts`, and
//! `windowsKeyboardMapper.ts` in `src/vs/workbench/services/keybinding/common`.

use std::time::Duration;

use gpui::{
    Action, App, Global, InputPreference, KeyContext, KeybindingKeystroke, Keystroke,
    KeystrokeEvent, Modifiers, Task, Window,
};
use settings::{Chord, Context, Resolution, Resolver, Rule, Value, default_rules};

/// How long the first key of a longer binding waits for the next.
const CHORD_TIMEOUT: Duration = Duration::from_secs(5);
/// How long the status bar says that keys were no command.
const MISSING_CHORD_TIME: Duration = Duration::from_secs(10);

/// Runs the command with this id, in the editor that has the focus or in the window.
#[derive(Debug, Clone, PartialEq, Action)]
#[action(namespace = keymap, no_json)]
pub struct RunCommand {
    pub id: String,
    pub args: Value,
}

struct Keymap {
    /// From `keybindings.json`.
    user: Vec<Rule>,
    /// For the current keyboard layout.
    resolver: Resolver,
    pending: Option<Pending>,
    /// What the status bar says about the keys, and the wait before it hides.
    message: Option<(String, Option<Task<()>>)>,
}

impl Global for Keymap {}

/// The keys of a longer binding so far.
struct Pending {
    keys: Vec<Chord>,
    _timeout: Task<()>,
}

/// Starts handling keys, with VS Code's defaults.
pub fn install(cx: &mut App) {
    cx.set_global(Keymap {
        user: Vec::new(),
        resolver: Resolver::default(),
        pending: None,
        message: None,
    });
    rebuild(cx);
    cx.on_keyboard_layout_change(rebuild).detach();
    cx.intercept_keystrokes(press).detach();
}

/// Replaces the user's rules. They win from the defaults.
pub fn set_user_rules(rules: Vec<Rule>, cx: &mut App) {
    cx.global_mut::<Keymap>().user = rules;
    rebuild(cx);
}

/// Forgets the first key of a longer binding.
pub fn cancel_pending(cx: &mut App) {
    let keymap = cx.global_mut::<Keymap>();
    if keymap.pending.take().is_some() {
        keymap.message = None;
        cx.refresh_windows();
    }
}

/// What the status bar says about the keys pressed, as VS Code's `abstractKeybindingService.ts`:
/// that a longer binding waits for its next key, or that keys were no command.
pub fn status_message(cx: &App) -> Option<&str> {
    cx.try_global::<Keymap>()?
        .message
        .as_ref()
        .map(|(text, _)| text.as_str())
}

/// The keys shown for a command in a menu, where the focus has `context`: `Ctrl+K Ctrl+O`.
pub fn label_for(command: &str, context: &[KeyContext], cx: &App) -> Option<String> {
    let keymap = cx.try_global::<Keymap>()?;
    let keys = keymap.resolver.primary(command, &self::context(context))?;
    Some(keys.iter().map(Chord::label).collect::<Vec<_>>().join(" "))
}

fn labels(keys: &[Chord]) -> String {
    keys.iter().map(Chord::label).collect::<Vec<_>>().join(", ")
}

fn rebuild(cx: &mut App) {
    let here = |mut rule: Rule| {
        for chord in &mut rule.keys {
            *chord = on_this_layout(chord, cx);
        }
        rule
    };
    let defaults = default_rules().into_iter().map(here).collect();
    let user = cx.global::<Keymap>().user.iter().cloned().map(here);
    let resolver = Resolver::new(defaults, user.collect());
    cx.global_mut::<Keymap>().resolver = resolver;
}

/// GPUI's names that are not VS Code's.
const NAMES: [(&str, &str); 3] = [
    ("menu", "contextmenu"),
    ("back", "browserback"),
    ("forward", "browserforward"),
];

/// A binding names the character a key has on a US keyboard. The same key can have another one
/// here.
fn on_this_layout(chord: &Chord, cx: &App) -> Chord {
    let keystroke = Keystroke {
        modifiers: Modifiers {
            control: chord.ctrl,
            alt: chord.alt,
            shift: chord.shift,
            platform: chord.win,
            function: false,
        },
        key: chord.key.clone(),
        key_char: None,
    };
    with_shift_of(
        chord,
        &cx.keyboard_mapper().map_key_equivalent(keystroke, true),
    )
}

/// GPUI drops Shift when this layout does not have the key.
fn with_shift_of(chord: &Chord, mapped: &KeybindingKeystroke) -> Chord {
    Chord {
        shift: chord.shift,
        ..to_chord(mapped)
    }
}

fn to_chord(keystroke: &KeybindingKeystroke) -> Chord {
    let key = keystroke.key();
    let name = NAMES.iter().find(|(gpui, _)| *gpui == key);
    let modifiers = keystroke.modifiers();
    Chord {
        ctrl: modifiers.control,
        shift: modifiers.shift,
        alt: modifiers.alt,
        win: modifiers.platform,
        key: name.map_or(key, |(_, vs_code)| vs_code).to_owned(),
    }
}

/// What is true where the focus is, from the outside in.
fn context(stack: &[KeyContext]) -> Context {
    let mut context = Context::default();
    for entry in stack
        .iter()
        .flat_map(|part| part.primary().into_iter().chain(part.secondary()))
    {
        match &entry.value {
            Some(value) => context.set_text(entry.key.as_str(), value.as_str()),
            None => context.set_flag(entry.key.as_str()),
        }
    }
    context
}

/// Handles a key before GPUI and the editor do.
fn press(event: &KeystrokeEvent, window: &mut Window, cx: &mut App) {
    if event.keystroke.is_modifier_key() {
        return;
    }
    // AltGr, which Windows reports as Ctrl and Alt, types a character here.
    if event.input_preference == InputPreference::CharacterInput
        && cx.global::<Keymap>().pending.is_none()
    {
        return;
    }
    let keystroke = event.keystroke.clone();
    let key = to_chord(&cx.keyboard_mapper().map_key_equivalent(keystroke, false));
    let context = context(&event.context_stack);
    let keymap = cx.global_mut::<Keymap>();
    let mut keys = keymap.pending.take().map_or(Vec::new(), |held| held.keys);
    if !keys.is_empty() {
        keymap.message = None;
        window.refresh();
    }
    match keymap.resolver.resolve(&context, &keys, &key) {
        // The key is for the text.
        Resolution::Nothing | Resolution::Run("", _) if keys.is_empty() => return,
        Resolution::Nothing | Resolution::Run("", _) => {
            let text = format!(
                "The key combination ({}, {}) is not a command.",
                labels(&keys),
                key.label()
            );
            let hide = cx.spawn(async |cx| {
                cx.background_executor().timer(MISSING_CHORD_TIME).await;
                cx.update(|cx| {
                    cx.global_mut::<Keymap>().message = None;
                    cx.refresh_windows();
                });
            });
            cx.global_mut::<Keymap>().message = Some((text, Some(hide)));
        }
        Resolution::MoreChords => {
            keys.push(key);
            let text = if keys.len() == 1 {
                format!(
                    "({}) was pressed. Waiting for second key of chord...",
                    labels(&keys)
                )
            } else {
                format!(
                    "({}) was pressed. Waiting for next key of chord...",
                    labels(&keys)
                )
            };
            cx.global_mut::<Keymap>().message = Some((text, None));
            window.refresh();
            let timeout = cx.spawn(async |cx| {
                cx.background_executor().timer(CHORD_TIMEOUT).await;
                cx.update(cancel_pending);
            });
            cx.global_mut::<Keymap>().pending = Some(Pending {
                keys,
                _timeout: timeout,
            });
        }
        Resolution::Run(id, args) => {
            let run = RunCommand {
                id: id.to_owned(),
                args: args.clone(),
            };
            window.dispatch_action(Box::new(run), cx);
        }
    }
    cx.stop_propagation();
}

#[cfg(test)]
mod tests {
    use gpui::{Entity, KeyDownEvent, TestAppContext, VisualTestContext};
    use settings::user_rules;

    use super::*;
    use crate::editor_view::EditorView;
    use crate::editor_view::tests::open;

    fn set_rules(text: &str, cx: &mut VisualTestContext) {
        let (rules, problems) = user_rules(text).unwrap();
        assert_eq!(problems, [""; 0]);
        cx.update(|_, cx| set_user_rules(rules, cx));
    }

    #[track_caller]
    fn check(view: &Entity<EditorView>, cx: &mut VisualTestContext, expected: &str) {
        let text = cx.update(|_, cx| view.read(cx).editor.buffer().text());
        assert_eq!(text, expected);
    }

    #[gpui::test]
    fn a_chord_skips_an_occurrence(cx: &mut TestAppContext) {
        let (view, cx) = open("ab ab ab", cx);
        cx.simulate_keystrokes("ctrl-d ctrl-d ctrl-k ctrl-d backspace");
        check(&view, cx, " ab ");
    }

    #[gpui::test]
    fn a_key_that_does_not_end_a_chord_does_nothing(cx: &mut TestAppContext) {
        let (view, cx) = open("", cx);
        cx.simulate_keystrokes("ctrl-k x y");
        check(&view, cx, "y");
        // A modifier alone does not end it.
        cx.simulate_keystrokes("ctrl-k");
        cx.simulate_modifiers_change(Modifiers::shift());
        cx.simulate_modifiers_change(Modifiers::none());
        cx.simulate_keystrokes("x z");
        check(&view, cx, "yz");
    }

    #[gpui::test]
    fn the_status_bar_says_what_a_chord_waits_for(cx: &mut TestAppContext) {
        let (_view, cx) = open("", cx);
        let message =
            |cx: &mut VisualTestContext| cx.update(|_, cx| status_message(cx).map(str::to_owned));
        cx.simulate_keystrokes("ctrl-k");
        assert_eq!(
            message(cx).as_deref(),
            Some("(Ctrl+K) was pressed. Waiting for second key of chord...")
        );
        // A key that ends no binding: for ten seconds.
        cx.simulate_keystrokes("x");
        assert_eq!(
            message(cx).as_deref(),
            Some("The key combination (Ctrl+K, X) is not a command.")
        );
        cx.executor().advance_clock(MISSING_CHORD_TIME);
        cx.run_until_parked();
        assert_eq!(message(cx), None);
        // A binding that runs takes the message away.
        cx.simulate_keystrokes("ctrl-k");
        cx.simulate_keystrokes("ctrl-l");
        assert_eq!(message(cx), None);
        // So does the wait running out.
        cx.simulate_keystrokes("ctrl-k");
        cx.executor().advance_clock(CHORD_TIMEOUT);
        cx.run_until_parked();
        assert_eq!(message(cx), None);
    }

    #[gpui::test]
    fn a_chord_ends_after_five_seconds(cx: &mut TestAppContext) {
        let (view, cx) = open("", cx);
        cx.simulate_keystrokes("ctrl-k");
        cx.executor().advance_clock(Duration::from_secs(4));
        cx.simulate_keystrokes("x");
        check(&view, cx, "");
        cx.simulate_keystrokes("ctrl-k");
        cx.executor().advance_clock(CHORD_TIMEOUT);
        cx.run_until_parked();
        cx.simulate_keystrokes("x");
        check(&view, cx, "x");
    }

    #[gpui::test]
    fn a_character_with_altgr_wins_from_a_key(cx: &mut TestAppContext) {
        let (view, cx) = open("", cx);
        set_rules(
            r#"[{ "key": "ctrl+alt+q", "command": "type", "args": { "text": "x" } }]"#,
            cx,
        );
        // Windows reports AltGr as Ctrl and Alt. GPUI tells whether the key types something.
        for (prefer_character_input, expected) in [(true, ""), (false, "x")] {
            cx.simulate_event(KeyDownEvent {
                keystroke: Keystroke {
                    key_char: Some("@".into()),
                    ..Keystroke::parse("ctrl-alt-q").unwrap()
                },
                is_held: false,
                prefer_character_input,
            });
            // The test window does not type what is left over; the real one does.
            check(&view, cx, expected);
        }
    }

    #[test]
    fn a_key_that_this_layout_does_not_have_keeps_its_shift() {
        let chords = settings::parse_chords("ctrl+shift+-").unwrap();
        // What GPUI returns on a French keyboard.
        let mapped = KeybindingKeystroke::from_keystroke(Keystroke::parse("ctrl--").unwrap());
        assert_eq!(with_shift_of(&chords[0], &mapped), chords[0]);
    }

    #[gpui::test]
    fn the_users_keys_win(cx: &mut TestAppContext) {
        let (view, cx) = open("ab", cx);
        let rules = r#"[
            { "key": "ctrl+e", "command": "type", "args": { "text": "é" } },
            { "key": "x", "command": "deleteRight", "when": "!editorHasSelection" },
            { "key": "ctrl+a", "command": "-editor.action.selectAll" },
            { "key": "enter", "command": "" },
        ]"#;
        set_rules(rules, cx);
        cx.simulate_keystrokes("ctrl-e x");
        check(&view, cx, "éb");
        // Without a command, a key is for the text, and Enter types nothing by itself.
        cx.simulate_keystrokes("ctrl-a delete");
        check(&view, cx, "é");
        cx.simulate_keystrokes("shift-home x");
        check(&view, cx, "x");
        set_rules("[]", cx);
        cx.simulate_keystrokes("ctrl-a x");
        check(&view, cx, "x");
    }
}
