//! Finds the command for a key. Follows VS Code 1.150.0's
//! `src/vs/platform/keybinding/common/keybindingResolver.ts`.

use crate::{Chord, Context, Rule, Value};

/// What a key does.
#[derive(Debug, PartialEq)]
pub enum Resolution<'a> {
    Nothing,
    /// It is the start of a longer binding.
    MoreChords,
    /// Runs a command. Without a name, the user has made the key free.
    Run(&'a str, &'a Value),
}

/// The rules in order. A later rule wins.
#[derive(Debug, Default)]
pub struct Resolver(Vec<Rule>);

impl Resolver {
    /// A rule with `-` before its command removes defaults.
    pub fn new(defaults: Vec<Rule>, user: Vec<Rule>) -> Self {
        let is_removal = |rule: &Rule| rule.command.starts_with('-');
        let (removals, defaults): (Vec<Rule>, Vec<Rule>) =
            defaults.into_iter().partition(is_removal);
        let (more, user): (Vec<Rule>, Vec<Rule>) = user.into_iter().partition(is_removal);
        let stays = |rule: &Rule| {
            !removals.iter().chain(&more).any(|removal| {
                removal.command[1..] == rule.command
                    && rule.keys.starts_with(&removal.keys)
                    && rule.when.implies(&removal.when)
            })
        };
        Self(defaults.into_iter().filter(stays).chain(user).collect())
    }

    /// The keys shown for a command, as in a menu: `lookupPrimaryKeybinding`. The last of its
    /// bindings whose when-clause holds, or else its last one.
    pub fn primary(&self, command: &str, context: &Context) -> Option<&[Chord]> {
        let mut rules = self
            .0
            .iter()
            .filter(|rule| rule.command == command && !rule.keys.is_empty());
        let all: Vec<&Rule> = rules.by_ref().collect();
        let found = match all.as_slice() {
            [] => return None,
            [only] => only,
            _ => all
                .iter()
                .rev()
                .find(|rule| rule.when.matches(context))
                .unwrap_or(&all[all.len() - 1]),
        };
        Some(&found.keys)
    }

    /// Finds what `key` does after the keys in `before`, which wait for the rest of a binding.
    pub fn resolve(&self, context: &Context, before: &[Chord], key: &Chord) -> Resolution<'_> {
        let found = self.0.iter().rev().find(|rule| {
            rule.keys.get(before.len()) == Some(key)
                && rule.keys.starts_with(before)
                && rule.when.matches(context)
        });
        match found {
            None => Resolution::Nothing,
            Some(rule) if rule.keys.len() > before.len() + 1 => Resolution::MoreChords,
            Some(rule) => Resolution::Run(&rule.command, &rule.args),
        }
    }
}

/// Ported from VS Code 1.150.0 (MIT, Copyright (c) Microsoft Corporation):
/// `src/vs/platform/keybinding/test/common/keybindingResolver.test.ts`.
#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::{When, parse_chords};

    /// Keys, command and when-clause. Keys and clause can be empty.
    type Parts<'a> = (&'a str, &'a str, &'a str);

    fn rules(parts: &[Parts]) -> Vec<Rule> {
        let rule = |&(keys, command, when): &Parts| Rule {
            keys: parse_chords(keys).unwrap_or_default(),
            command: command.into(),
            args: Value::Null,
            when: When::parse(when).unwrap_or_default(),
        };
        parts.iter().map(rule).collect()
    }

    #[test]
    fn the_keys_shown_for_a_command_are_its_last_that_apply() {
        let resolver = Resolver::new(
            rules(&[
                ("delete", "moveFileToTrash", "canTrash"),
                ("shift+delete", "deleteFile", ""),
                ("delete", "deleteFile", "!canTrash"),
                ("ctrl+c", "copy", ""),
            ]),
            Vec::new(),
        );
        let keys = |command: &str, flag: Option<&str>| {
            let mut context = Context::default();
            if let Some(flag) = flag {
                context.set_flag(flag);
            }
            let found = resolver
                .primary(command, &context)
                .map(|keys| keys.to_vec());
            found.map(|keys| keys.iter().map(Chord::label).collect::<Vec<_>>().join(" "))
        };
        assert_eq!(keys("copy", None).as_deref(), Some("Ctrl+C"));
        assert_eq!(
            keys("deleteFile", Some("canTrash")).as_deref(),
            Some("Shift+Delete")
        );
        assert_eq!(keys("deleteFile", None).as_deref(), Some("Delete"));
        // Only one binding: shown whatever the context.
        assert_eq!(keys("moveFileToTrash", None).as_deref(), Some("Delete"));
        assert_eq!(keys("paste", None), None);
    }

    #[track_caller]
    fn left(defaults: &[Parts], user: &[Parts], expected: &[Parts]) {
        let resolver = Resolver::new(rules(defaults), rules(user));
        assert_eq!(resolver.0, rules(expected));
    }

    const YES1: Parts = ("a", "yes1", "x1 == a");
    const YES2: Parts = ("b", "yes2", "x2 == b");

    #[test]
    fn removals() {
        let yes3 = ("c", "yes3", "x3 == c");
        left(&[YES1, YES2], &[yes3], &[YES1, YES2, yes3]);
        // Another when-clause, and another key.
        for removal in [("a", "-yes1", "x1 == b"), ("b", "-yes1", "x1 == a")] {
            left(&[YES1, YES2], &[removal], &[YES1, YES2]);
        }
        // The same, any key, any when-clause, and neither.
        for removal in [
            ("a", "-yes1", "x1 == a"),
            ("", "-yes1", "x1 == a"),
            ("a", "-yes1", ""),
            ("", "-yes1", ""),
        ] {
            left(&[YES1, YES2], &[removal], &[YES2]);
        }
    }

    #[test]
    fn issues_about_removals() {
        // Issue #138997.
        left(&[YES1, YES2, ("", "-yes1", "")], &[], &[YES2]);
        // Issue #140884.
        let default = ("a", "command1", "");
        let remove = ("a", "-command1", "");
        left(&[default], &[remove, default], &[default]);
        // Issue #141638.
        let narrow = ("a", "command1", "a == 1");
        left(&[default], &[narrow, remove], &[narrow]);
        // Issue #157751.
        let bare = "editorTextFocus && activeEditor != a.notebook && langId in julia.ids";
        let quoted = "editorTextFocus && activeEditor != 'a.notebook' && langId in 'julia.ids'";
        left(
            &[("a", "command1", bare)],
            &[("a", "-command1", quoted)],
            &[],
        );
        // Issue #293802.
        let (wide, narrow) = ("inInput", "inInput && !withinDiff");
        left(
            &[("a", "command1", narrow)],
            &[("a", "-command1", wide)],
            &[],
        );
        let wide = ("a", "command1", wide);
        left(&[wide], &[("a", "-command1", narrow)], &[wide]);
        // Issue #160604.
        left(&[default], &[("a", "-command1", "true")], &[]);
    }

    #[track_caller]
    fn resolves(resolver: &Resolver, keys: &str, flags: &[&str], expected: Resolution) {
        let mut context = Context::default();
        for flag in flags {
            context.set_flag(*flag);
        }
        let keys = parse_chords(keys).unwrap();
        let (key, before) = keys.split_last().unwrap();
        assert_eq!(resolver.resolve(&context, before, key), expected);
    }

    #[test]
    fn a_key_needs_its_when_clause_and_passes_arguments() {
        let args = json!({ "text": "no" });
        let mut rules = rules(&[("ctrl+shift+z", "yes", "bar")]);
        rules[0].args = args.clone();
        let resolver = Resolver::new(rules, Vec::new());
        let yes = Resolution::Run("yes", &args);
        resolves(&resolver, "ctrl+shift+z", &["bar"], yes);
        resolves(&resolver, "ctrl+shift+z", &[], Resolution::Nothing);
        resolves(&resolver, "ctrl+z", &["bar"], Resolution::Nothing);
    }

    #[test]
    fn the_last_rule_that_matches_wins() {
        let defaults = rules(&[
            // Never used: the next has the same key and no when-clause.
            ("ctrl+x", "first", "key1"),
            ("ctrl+x", "second", ""),
            ("ctrl+x", "third", "key2"),
            ("ctrl+y ctrl+z", "fourth", ""),
            // Wins from the longer one before it.
            ("ctrl+y", "fifth", "key3"),
            ("ctrl+k ctrl+a", "sixth", ""),
            ("ctrl+k ctrl+b", "seventh", "key1"),
            ("ctrl+k ctrl+b ctrl+c", "eighth", "key2"),
        ]);
        let resolver = Resolver::new(defaults, rules(&[("ctrl+x", "", "key3")]));
        let run = |command| Resolution::Run(command, &Value::Null);
        let more = || Resolution::MoreChords;
        for (keys, flags, expected) in [
            ("ctrl+x", &["key1"][..], run("second")),
            ("ctrl+x", &["key1", "key2"], run("third")),
            ("ctrl+x", &["key2", "key3"], run("")),
            ("ctrl+y", &[], more()),
            ("ctrl+y ctrl+z", &[], run("fourth")),
            ("ctrl+y", &["key3"], run("fifth")),
            ("ctrl+k", &[], more()),
            ("ctrl+k ctrl+a", &[], run("sixth")),
            ("ctrl+k ctrl+b", &[], Resolution::Nothing),
            ("ctrl+k ctrl+b", &["key1"], run("seventh")),
            ("ctrl+k ctrl+b", &["key2"], more()),
            ("ctrl+k ctrl+b ctrl+c", &["key2"], run("eighth")),
            ("ctrl+a", &[], Resolution::Nothing),
        ] {
            resolves(&resolver, keys, flags, expected);
        }
    }
}
