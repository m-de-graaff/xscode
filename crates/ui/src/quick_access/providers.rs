//! The providers of quick access, and the prefix of the text in the box that picks each, as VS
//! Code 1.150.0 registers them (`src/vs/platform/quickinput/common/quickAccess.ts`'s
//! `QuickAccessRegistry`, and the `registerQuickAccessProvider` calls of the workbench, MIT,
//! Copyright (c) Microsoft Corporation). The longest prefix the text starts with wins; the
//! provider without a prefix takes the rest.

/// What fills the pick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Provider {
    /// No prefix: Go to File.
    Files,
    /// `?`: the providers, to pick one.
    Help,
    /// `:`: Go to Line.
    Line,
    /// `@`: Go to Symbol in Editor.
    Symbols,
    /// `>`: the command palette.
    Commands,
    /// `edt active `: the editors of the active group, by most recent use.
    ActiveGroupEditors,
    /// `edt `: every editor, group by group.
    AllEditors,
    /// `edt mru `: every editor, by most recent use.
    AllEditorsByUse,
    /// `view `: the views.
    Views,
    /// `%`: text in the folder's files.
    TextSearch,
}

impl Provider {
    /// Whether it lists the open editors.
    pub fn lists_editors(self) -> bool {
        matches!(
            self,
            Provider::ActiveGroupEditors | Provider::AllEditors | Provider::AllEditorsByUse
        )
    }
}

/// A line of the help provider.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HelpEntry {
    /// The prefix the row puts in the box, when it is not the provider's own.
    pub prefix: Option<&'static str>,
    pub description: &'static str,
    /// The command whose key the row shows.
    pub command: Option<&'static str>,
}

/// A provider, its prefix, the text in its empty box, and its lines in `?`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Registration {
    pub provider: Provider,
    pub prefix: &'static str,
    pub placeholder: &'static str,
    pub help: &'static [HelpEntry],
    /// Whether the pick filters the provider's rows: Go to Line shows its one row, and Go to
    /// File scores its own.
    pub filters: bool,
    /// Keys for the bindings of the pick, as `inFilesPicker`.
    pub context_keys: &'static [&'static str],
}

/// The providers, longest prefix first, as `registerQuickAccessProvider` sorts them.
pub const PROVIDERS: &[Registration] = &[
    Registration {
        provider: Provider::Files,
        prefix: "",
        placeholder: "Search files by name (append : to go to line or @ to go to symbol)",
        help: &[HelpEntry {
            prefix: None,
            description: "Go to File",
            command: Some("workbench.action.quickOpen"),
        }],
        filters: false,
        context_keys: &["inQuickOpen", "inFilesPicker"],
    },
    Registration {
        provider: Provider::Help,
        prefix: "?",
        placeholder: "Type '?' to get help on the actions you can take from here.",
        help: &[HelpEntry {
            prefix: None,
            description: "Show all Quick Access Providers",
            command: None,
        }],
        filters: true,
        context_keys: &["inQuickOpen"],
    },
    Registration {
        provider: Provider::Line,
        prefix: ":",
        placeholder: "Type the line number and optional column to go to (e.g. :42:5 for line 42, column 5). Type :: to go to a character offset (e.g. ::1024 for character 1024 from the start of the file). Use negative values to navigate backwards.",
        help: &[HelpEntry {
            prefix: None,
            description: "Go to Line/Column",
            command: Some("workbench.action.gotoLine"),
        }],
        filters: false,
        context_keys: &["inQuickOpen"],
    },
    Registration {
        provider: Provider::Symbols,
        prefix: "@",
        placeholder: "Type the name of a symbol to go to.",
        help: &[
            HelpEntry {
                prefix: None,
                description: "Go to Symbol in Editor",
                command: Some("workbench.action.gotoSymbol"),
            },
            HelpEntry {
                prefix: Some("@:"),
                description: "Go to Symbol in Editor by Category",
                command: None,
            },
        ],
        filters: false,
        context_keys: &["inQuickOpen", "inFileSymbolsPicker"],
    },
    Registration {
        provider: Provider::Commands,
        prefix: ">",
        placeholder: "Type the name of a command to run.",
        help: &[HelpEntry {
            prefix: None,
            description: "Show and Run Commands",
            command: Some("workbench.action.showCommands"),
        }],
        filters: false,
        context_keys: &["inQuickOpen", "inCommandsPicker"],
    },
    Registration {
        provider: Provider::ActiveGroupEditors,
        prefix: "edt active ",
        placeholder: "Type the name of an editor to open it.",
        help: &[HelpEntry {
            prefix: None,
            description: "Show Editors in Active Group by Most Recently Used",
            command: Some("workbench.action.showEditorsInActiveGroup"),
        }],
        filters: true,
        context_keys: &["inQuickOpen"],
    },
    Registration {
        provider: Provider::AllEditors,
        prefix: "edt ",
        placeholder: "Type the name of an editor to open it.",
        help: &[HelpEntry {
            prefix: None,
            description: "Show All Opened Editors By Appearance",
            command: Some("workbench.action.showAllEditors"),
        }],
        filters: true,
        context_keys: &["inQuickOpen"],
    },
    Registration {
        provider: Provider::AllEditorsByUse,
        prefix: "edt mru ",
        placeholder: "Type the name of an editor to open it.",
        help: &[HelpEntry {
            prefix: None,
            description: "Show All Opened Editors By Most Recently Used",
            command: Some("workbench.action.showAllEditorsByMostRecentlyUsed"),
        }],
        filters: true,
        context_keys: &["inQuickOpen"],
    },
    Registration {
        provider: Provider::Views,
        prefix: "view ",
        placeholder: "Type the name of a view, output channel or terminal to open.",
        help: &[HelpEntry {
            prefix: None,
            description: "Open View",
            command: Some("workbench.action.openView"),
        }],
        filters: false,
        context_keys: &["inQuickOpen"],
    },
    Registration {
        provider: Provider::TextSearch,
        prefix: "%",
        placeholder: "Search for text in your workspace files.",
        help: &[HelpEntry {
            prefix: None,
            description: "Search for Text",
            command: Some("workbench.action.quickTextSearch"),
        }],
        filters: false,
        context_keys: &["inQuickOpen", "inTextSearchPicker"],
    },
];

/// `getQuickAccessProvider`: the provider for the text in the box.
pub fn provider_for(value: &str) -> Option<&'static Registration> {
    let mut by_length: Vec<&Registration> = PROVIDERS.iter().collect();
    by_length.sort_by_key(|registration| std::cmp::Reverse(registration.prefix.len()));
    let prefixed = by_length.iter().find(|registration| {
        !registration.prefix.is_empty() && value.starts_with(registration.prefix)
    });
    prefixed
        .or_else(|| {
            by_length
                .iter()
                .find(|registration| registration.prefix.is_empty())
        })
        .copied()
}

/// A row of `?`: the prefix it puts in the box, what the row shows, and the command whose key it
/// shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HelpRow {
    pub prefix: &'static str,
    /// The prefix, or `…` for the provider without one.
    pub label: String,
    pub description: &'static str,
    pub command: Option<&'static str>,
}

/// `HelpQuickAccessProvider.getQuickAccessProviders`: every line of every provider but `?`, by
/// prefix.
pub fn help_rows() -> Vec<HelpRow> {
    let mut registrations: Vec<&Registration> = PROVIDERS
        .iter()
        .filter(|registration| registration.provider != Provider::Help)
        .collect();
    registrations.sort_by_key(|registration| registration.prefix);
    registrations
        .into_iter()
        .flat_map(|registration| {
            registration.help.iter().map(|entry| {
                let prefix = entry.prefix.unwrap_or(registration.prefix);
                HelpRow {
                    prefix,
                    label: if prefix.is_empty() {
                        "\u{2026}".to_owned()
                    } else {
                        prefix.to_owned()
                    },
                    description: entry.description,
                    command: entry.command,
                }
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_prefix_picks_the_provider() {
        let provider = |value| provider_for(value).map(|registration| registration.provider);
        assert_eq!(provider("?"), Some(Provider::Help));
        assert_eq!(provider("?:"), Some(Provider::Help));
        assert_eq!(provider(":12"), Some(Provider::Line));
        assert_eq!(provider("@:"), Some(Provider::Symbols));
        assert_eq!(provider("edt a"), Some(Provider::AllEditors));
        assert_eq!(provider("edt active a"), Some(Provider::ActiveGroupEditors));
        assert_eq!(provider("edt mru "), Some(Provider::AllEditorsByUse));
        assert_eq!(provider("edt"), Some(Provider::Files));
        assert_eq!(provider("view "), Some(Provider::Views));
        assert_eq!(provider("%fn main"), Some(Provider::TextSearch));
        assert_eq!(provider(""), Some(Provider::Files));
        assert_eq!(provider("main.rs:12"), Some(Provider::Files));
    }

    #[test]
    fn help_lists_every_provider_but_itself() {
        let rows = help_rows();
        assert!(rows.iter().all(|row| row.prefix != "?"));
        let mut prefixes: Vec<&str> = rows.iter().map(|row| row.prefix).collect();
        prefixes.sort();
        assert_eq!(
            rows.iter().map(|row| row.prefix).collect::<Vec<_>>(),
            prefixes
        );
        let line = rows.iter().find(|row| row.prefix == ":").unwrap();
        assert_eq!(
            (line.label.as_str(), line.description),
            (":", "Go to Line/Column")
        );
    }
}
