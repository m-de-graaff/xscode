//! The default keys, and `keybindings.json`. Follows VS Code 1.150.0's
//! `src/vs/workbench/services/keybinding/common/keybindingIO.ts`.

use serde_json::Value;

use crate::{Chord, When, json, parse_chords};

/// Keys and what they do.
#[derive(Debug, Clone, PartialEq)]
pub struct Rule {
    /// Pressed one after the other. Empty only in a rule that removes a command from all its keys.
    pub keys: Vec<Chord>,
    /// The id of a command. With `-` before it, the default keys of that command are removed.
    /// Empty when the key does nothing.
    pub command: String,
    pub args: Value,
    pub when: When,
}

/// VS Code's defaults for Windows, for the commands that exist here.
pub fn default_rules() -> Vec<Rule> {
    let rules = user_rules(include_str!("default_keybindings.json"));
    // A test reads the file, so there is nothing to report.
    rules.map(|(rules, _)| rules).unwrap_or_default()
}

/// Reads the text of `keybindings.json`. Returns the rules, and what is wrong with those that are
/// left out. The error means that nothing can be read. All messages are for the user.
pub fn user_rules(text: &str) -> Result<(Vec<Rule>, Vec<String>), String> {
    let items = match json::parse(text)? {
        Some(Value::Array(items)) => items,
        Some(_) => return Err("Expected a list: [ ... ]".into()),
        None => Vec::new(),
    };
    let (mut rules, mut problems) = (Vec::new(), Vec::new());
    for (index, item) in items.iter().enumerate() {
        match rule(item) {
            Ok(rule) => rules.push(rule),
            Err(problem) => problems.push(format!("Keybinding {}: {problem}", index + 1)),
        }
    }
    Ok((rules, problems))
}

fn rule(item: &Value) -> Result<Rule, String> {
    let command = match item.get("command") {
        Some(Value::String(command)) => command.clone(),
        _ => return Err("It has no command.".into()),
    };
    let keys = match item.get("key") {
        Some(Value::String(keys)) => parse_chords(keys)?,
        None if command.starts_with('-') => Vec::new(),
        _ => return Err("It has no key.".into()),
    };
    let when = match item.get("when") {
        Some(Value::String(when)) if !when.trim().is_empty() => When::parse(when)?,
        _ => When::default(),
    };
    Ok(Rule {
        keys,
        command,
        args: item.get("args").cloned().unwrap_or_default(),
        when,
    })
}

/// Some are ported from VS Code 1.150.0 (MIT, Copyright (c) Microsoft Corporation):
/// `src/vs/workbench/services/keybinding/test/browser/keybindingIO.test.ts`.
#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn rules_are_read() {
        let text = r#"// Place your key bindings in this file to override the defaults
        [
            { "key": "ctrl+k ctrl+f", "command": "first", "when": [], "args": { "text": "a" } },
            { "key": "f1", "command": "second", "when": "a && b" },
            { "key": "ctrl+d", "command": "-third" },
            { "command": "-fourth" },
            { "key": "ctrl+s", "command": "" },
        ]"#;
        let rule = |keys: &str, command: &str| Rule {
            keys: parse_chords(keys).unwrap_or_default(),
            command: command.into(),
            args: Value::Null,
            when: When::default(),
        };
        let expected = vec![
            Rule {
                args: json!({ "text": "a" }),
                ..rule("ctrl+k ctrl+f", "first")
            },
            Rule {
                when: When::parse("a && b").unwrap(),
                ..rule("f1", "second")
            },
            rule("ctrl+d", "-third"),
            rule("", "-fourth"),
            rule("ctrl+s", ""),
        ];
        assert_eq!(user_rules(text), Ok((expected, Vec::new())));
    }

    #[test]
    fn invalid_rules_are_left_out_and_reported() {
        let text = r#"[
            { "key": "ctrl+a", "command": ["first", "second"] },
            { "key": [], "command": "first" },
            { "key": "", "command": "first" },
            { "key": "ctrl+[KeyA]", "command": "first" },
            { "key": "ctrl+a", "command": "first", "when": "a &&" },
            { "key": "ctrl+b", "command": "good" },
            "text"
        ]"#;
        let (rules, problems) = user_rules(text).unwrap();
        assert_eq!(rules.len(), 1);
        assert_eq!(
            problems,
            [
                "Keybinding 1: It has no command.",
                "Keybinding 2: It has no key.",
                "Keybinding 3: The key is empty.",
                "Keybinding 4: The key 'ctrl+[KeyA]' is not supported.",
                "Keybinding 5: The when-clause stops too early.",
                "Keybinding 7: It has no command.",
            ]
        );
    }

    #[test]
    fn a_file_can_be_empty_but_not_something_else() {
        assert_eq!(user_rules(""), Ok((Vec::new(), Vec::new())));
        assert!(user_rules("{}").is_err());
        assert!(user_rules("[").is_err());
    }

    #[test]
    fn the_defaults_are_all_valid() {
        let (rules, problems) = user_rules(include_str!("default_keybindings.json")).unwrap();
        assert_eq!(problems, [""; 0]);
        assert_eq!(default_rules(), rules);
        assert!(rules.iter().all(|rule| !rule.command.is_empty()));
    }
}
