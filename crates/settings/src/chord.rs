//! Keys as `keybindings.json` writes them. Follows VS Code 1.150.0's
//! `src/vs/base/common/keybindingParser.ts` and the key names of `keyCodes.ts`.

/// One key with its modifiers, such as `ctrl+k`. A binding is one or more, pressed in turn.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Chord {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub win: bool,
    /// VS Code's name, in lower case. A character is the one on a US keyboard without Shift.
    pub key: String,
}

/// Names of more than one character, without `f1` to `f24`.
const NAMES: [&str; 18] = [
    "left",
    "up",
    "right",
    "down",
    "pageup",
    "pagedown",
    "end",
    "home",
    "tab",
    "enter",
    "escape",
    "space",
    "backspace",
    "delete",
    "insert",
    "contextmenu",
    "browserback",
    "browserforward",
];

/// Windows' names for keys, which VS Code accepts too.
const OEM_NAMES: [(&str, &str); 11] = [
    ("oem_1", ";"),
    ("oem_plus", "="),
    ("oem_comma", ","),
    ("oem_minus", "-"),
    ("oem_period", "."),
    ("oem_2", "/"),
    ("oem_3", "`"),
    ("oem_4", "["),
    ("oem_5", "\\"),
    ("oem_6", "]"),
    ("oem_7", "'"),
];

/// Reads keys such as `ctrl+k ctrl+d`. The error is for the user.
pub fn parse_chords(text: &str) -> Result<Vec<Chord>, String> {
    let chords: Result<Vec<Chord>, String> = text.split_whitespace().map(parse_chord).collect();
    match chords {
        Ok(chords) if chords.is_empty() => Err("The key is empty.".into()),
        chords => chords,
    }
}

fn parse_chord(text: &str) -> Result<Chord, String> {
    let lower = text.to_lowercase();
    let mut rest = lower.as_str();
    let mut chord = Chord::default();
    'modifiers: loop {
        for (name, modifier) in [
            ("ctrl", &mut chord.ctrl),
            ("shift", &mut chord.shift),
            ("alt", &mut chord.alt),
        ] {
            if let Some(after) = after_modifier(rest, name) {
                (*modifier, rest) = (true, after);
                continue 'modifiers;
            }
        }
        for name in ["meta", "win", "cmd"] {
            if let Some(after) = after_modifier(rest, name) {
                (chord.win, rest) = (true, after);
                continue 'modifiers;
            }
        }
        break;
    }
    chord.key = key_name(rest).ok_or_else(|| format!("The key '{text}' is not supported."))?;
    Ok(chord)
}

fn after_modifier<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    text.strip_prefix(name)?.strip_prefix(['+', '-'])
}

fn key_name(name: &str) -> Option<String> {
    if let Some((_, key)) = OEM_NAMES.iter().find(|(oem, _)| *oem == name) {
        return Some((*key).into());
    }
    let mut chars = name.chars();
    let known = match (chars.next(), chars.as_str()) {
        (Some(c), "") => c.is_ascii_alphanumeric() || "`-=[]\\;',./".contains(c),
        (Some('f'), number) => (1..=24).any(|n: u32| n.to_string() == number),
        _ => false,
    };
    (known || NAMES.contains(&name)).then(|| name.into())
}

/// Ported from VS Code 1.150.0 (MIT, Copyright (c) Microsoft Corporation):
/// `src/vs/workbench/services/keybinding/test/browser/keybindingIO.test.ts`.
impl Chord {
    /// How VS Code shows the key on Windows, such as `Ctrl+K` or `Ctrl+Shift+UpArrow`
    /// (`keybindingLabels.ts` `UILabelProvider`, `keyCodes.ts` `uiLabel`).
    pub fn label(&self) -> String {
        let mut label = String::new();
        for (on, name) in [
            (self.ctrl, "Ctrl+"),
            (self.shift, "Shift+"),
            (self.alt, "Alt+"),
            (self.win, "Windows+"),
        ] {
            if on {
                label.push_str(name);
            }
        }
        let key = match self.key.as_str() {
            "left" => "LeftArrow".to_owned(),
            "up" => "UpArrow".to_owned(),
            "right" => "RightArrow".to_owned(),
            "down" => "DownArrow".to_owned(),
            "pageup" => "PageUp".to_owned(),
            "pagedown" => "PageDown".to_owned(),
            "contextmenu" => "ContextMenu".to_owned(),
            "browserback" => "BrowserBack".to_owned(),
            "browserforward" => "BrowserForward".to_owned(),
            key => {
                let mut chars = key.chars();
                chars.next().map_or_else(String::new, |first| {
                    first.to_uppercase().chain(chars).collect()
                })
            }
        };
        label.push_str(&key);
        label
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_labeled_as_vs_code_shows_them() {
        let label = |text: &str| parse_chords(text).unwrap()[0].label();
        assert_eq!(label("ctrl+k"), "Ctrl+K");
        assert_eq!(label("ctrl+shift+alt+up"), "Ctrl+Shift+Alt+UpArrow");
        assert_eq!(label("f12"), "F12");
        assert_eq!(label("ctrl+/"), "Ctrl+/");
        assert_eq!(label("escape"), "Escape");
    }

    /// `modifiers` has a letter for each: c, s, a and w.
    fn chord(modifiers: &str, key: &str) -> Chord {
        Chord {
            ctrl: modifiers.contains('c'),
            shift: modifiers.contains('s'),
            alt: modifiers.contains('a'),
            win: modifiers.contains('w'),
            key: key.into(),
        }
    }

    #[test]
    fn modifiers_and_keys() {
        for (text, modifiers, key) in [
            ("0", "", "0"),
            ("a", "", "a"),
            ("up", "", "up"),
            ("f12", "", "f12"),
            ("alt+a", "a", "a"),
            ("ctrl+a", "c", "a"),
            ("shift+a", "s", "a"),
            ("win+a", "w", "a"),
            ("meta+a", "w", "a"),
            ("cmd+a", "w", "a"),
            ("ctrl+shift+alt+win+a", "csaw", "a"),
            ("ctrl-shift-alt-win-a", "csaw", "a"),
            (" ctrl-shift-alt-win-A ", "csaw", "a"),
            ("ctrl+-", "c", "-"),
            ("ctrl--", "c", "-"),
            ("ctrl+\\", "c", "\\"),
            ("OEM_1", "", ";"),
            ("ctrl+OEM_PLUS", "c", "="),
            ("OEM_7", "", "'"),
        ] {
            assert_eq!(
                parse_chords(text),
                Ok(vec![chord(modifiers, key)]),
                "{text}"
            );
        }
        let two = vec![chord("c", "a"), chord("c", "up")];
        assert_eq!(parse_chords("ctrl+a ctrl+up"), Ok(two));
    }

    #[test]
    fn keys_that_do_not_work() {
        for text in [
            "", " ", "ctrl+", "ctrl", "ctrl++", "f25", "f01", "numpad1", "[KeyA]", "é",
        ] {
            assert!(parse_chords(text).is_err(), "{text}");
        }
    }
}
