//! VS Code's language ids, by a file's name and first line, for every language VS Code knows
//! without extensions. Icon themes pick icons by them (`languageIds`). Ports
//! `getLanguageIds` of VS Code 1.150.0's `src/vs/editor/common/services/languagesAssociations.ts`
//! (MIT, Copyright (c) Microsoft Corporation), and how `languagesRegistry.ts` registers the
//! `contributes.languages` of the built-in extensions, which `built_in.rs` lists.

mod built_in;

use std::sync::OnceLock;

/// What a file of a language is known by. VS Code's `ILanguageAssociation`.
#[derive(Debug, Clone)]
pub enum Association {
    /// The whole file name, case ignored.
    FileName(String),
    /// The end of the file name, such as `.ts` or `.d.ts`, case ignored.
    Extension(String),
    /// A glob pattern, case ignored. With a `/` in it, it matches the whole path.
    Pattern(String),
    /// A regular expression the first line starts with.
    FirstLine(regress::Regex),
}

#[derive(Debug, Clone)]
struct Item {
    id: String,
    association: Association,
}

/// The associations, in the order they were registered: a later one wins a tie.
#[derive(Debug, Clone, Default)]
pub struct LanguageIds {
    items: Vec<Item>,
}

/// The language id of a file that matches nothing.
pub const UNKNOWN_LANGUAGE_ID: &str = "unknown";

/// The language id of plain text, and of a new file (`modesRegistry.ts` `PLAINTEXT_LANGUAGE_ID`).
pub const PLAINTEXT_LANGUAGE_ID: &str = "plaintext";

impl LanguageIds {
    /// VS Code's own: Plain Text, then the `contributes.languages` of the extensions in its
    /// `extensions` folder, by the name of the folder.
    pub fn built_in() -> &'static LanguageIds {
        static BUILT_IN: OnceLock<LanguageIds> = OnceLock::new();
        BUILT_IN.get_or_init(|| {
            let mut ids = LanguageIds::default();
            for &(id, kind, value) in built_in::ASSOCIATIONS {
                let association = match kind {
                    built_in::Kind::FileName => Association::FileName(value.to_owned()),
                    built_in::Kind::Extension => Association::Extension(value.to_owned()),
                    built_in::Kind::Pattern => Association::Pattern(value.to_owned()),
                    built_in::Kind::FirstLine => match first_line(value) {
                        Some(regex) => Association::FirstLine(regex),
                        None => continue,
                    },
                };
                ids.register(id, association);
            }
            ids
        })
    }

    /// `registerPlatformLanguageAssociation`.
    pub fn register(&mut self, id: &str, association: Association) {
        let association = match association {
            Association::FileName(name) => Association::FileName(name.to_lowercase()),
            Association::Extension(ext) => Association::Extension(ext.to_lowercase()),
            Association::Pattern(pattern) => Association::Pattern(pattern.to_lowercase()),
            first_line => first_line,
        };
        self.items.push(Item {
            id: id.to_owned(),
            association,
        });
    }

    /// The language of a file, by its path, then its first line: `getLanguageIds(...)[0]`.
    /// `UNKNOWN_LANGUAGE_ID` when nothing matches.
    pub fn guess(&self, path: &str, first_line: Option<&str>) -> &str {
        let path = path.replace('\\', "/").to_lowercase();
        let name = path.rsplit('/').next().unwrap_or(&path);
        if !name.is_empty()
            && let Some(id) = self.by_path(&path, name)
        {
            return id;
        }
        let first_line = first_line.map(|line| line.strip_prefix('\u{feff}').unwrap_or(line));
        if let Some(line) = first_line.filter(|line| !line.is_empty())
            && let Some(id) = self.by_first_line(line)
        {
            return id;
        }
        UNKNOWN_LANGUAGE_ID
    }

    /// `getAssociationByPath`: a name, then the longest pattern, then the longest extension;
    /// the last registered wins a tie.
    fn by_path(&self, path: &str, name: &str) -> Option<&str> {
        let mut pattern: Option<(&str, usize)> = None;
        let mut extension: Option<(&str, usize)> = None;
        for item in self.items.iter().rev() {
            match &item.association {
                Association::FileName(file_name) if file_name == name => return Some(&item.id),
                Association::Pattern(glob) if pattern.is_none_or(|(_, len)| glob.len() > len) => {
                    let target = if glob.contains('/') { path } else { name };
                    if glob_matches(glob, target) {
                        pattern = Some((&item.id, glob.len()));
                    }
                }
                Association::Extension(ext)
                    if extension.is_none_or(|(_, len)| ext.len() > len) && name.ends_with(ext) =>
                {
                    extension = Some((&item.id, ext.len()));
                }
                _ => {}
            }
        }
        pattern.or(extension).map(|(id, _)| id)
    }

    fn by_first_line(&self, line: &str) -> Option<&str> {
        self.items
            .iter()
            .rev()
            .find_map(|item| match &item.association {
                Association::FirstLine(regex) if regex.find(line).is_some() => {
                    Some(item.id.as_str())
                }
                _ => None,
            })
    }
}

/// A `firstLine` of `contributes.languages`, anchored at the start as `languagesRegistry.ts`
/// anchors it. `None` when it is not a valid JavaScript regular expression.
pub fn first_line(pattern: &str) -> Option<regress::Regex> {
    let anchored = if pattern.starts_with('^') {
        pattern.to_owned()
    } else {
        format!("^{pattern}")
    };
    regress::Regex::new(&anchored).ok()
}

/// The language id of a file, by VS Code's own languages.
pub fn language_id(path: &str, first_line: Option<&str>) -> &'static str {
    LanguageIds::built_in().guess(path, first_line)
}

/// The name of a language, as VS Code's status bar shows it: its first alias, else its id
/// (`languagesRegistry.ts`' `getLanguageName`).
pub fn language_name(id: &str) -> &str {
    built_in::NAMES
        .iter()
        .find(|(known, _)| *known == id)
        .map(|(_, name)| *name)
        .filter(|name| !name.is_empty())
        .unwrap_or(id)
}

/// Every language VS Code knows without extensions that has a name, as id and name, in the
/// order they were registered.
pub fn languages() -> impl Iterator<Item = (&'static str, &'static str)> {
    built_in::NAMES
        .iter()
        .copied()
        .filter(|(_, name)| !name.is_empty())
}

/// Whether a path matches a glob pattern of VS Code's `glob.ts`, as far as the built-in languages
/// use it: `**` for any number of folders, `*` and `?` within a name. Both are lowercase, with `/`.
fn glob_matches(pattern: &str, path: &str) -> bool {
    let pattern: Vec<&str> = pattern.split('/').collect();
    let path: Vec<&str> = path.split('/').collect();
    segments_match(&pattern, &path)
}

fn segments_match(pattern: &[&str], path: &[&str]) -> bool {
    match pattern.split_first() {
        None => path.is_empty(),
        Some((&"**", rest)) => (0..=path.len()).any(|skip| segments_match(rest, &path[skip..])),
        Some((first, rest)) => match path.split_first() {
            Some((name, path_rest)) => {
                name_matches(first.as_bytes(), name.as_bytes()) && segments_match(rest, path_rest)
            }
            None => false,
        },
    }
}

fn name_matches(pattern: &[u8], name: &[u8]) -> bool {
    match pattern.split_first() {
        None => name.is_empty(),
        Some((b'*', rest)) => (0..=name.len()).any(|skip| name_matches(rest, &name[skip..])),
        Some((b'?', rest)) => !name.is_empty() && name_matches(rest, &name[1..]),
        Some((c, rest)) => name.first() == Some(c) && name_matches(rest, &name[1..]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn languages_have_their_first_alias_as_name() {
        assert_eq!(language_name("plaintext"), "Plain Text");
        assert_eq!(language_name("typescriptreact"), "TypeScript JSX");
        assert_eq!(language_name("jsonc"), "JSON with Comments");
        assert_eq!(language_name("rust"), "Rust");
        // Not a language VS Code knows: its id.
        assert_eq!(language_name("cobol"), "cobol");
        assert!(languages().any(|(id, _)| id == "rust"));
        assert!(languages().all(|(_, name)| !name.is_empty()));
    }

    #[test]
    fn globs_match_names_and_folders() {
        assert!(glob_matches("docker*", "docker-prod"));
        assert!(glob_matches(
            "*docker*compose*.yml",
            "my-docker-compose.yml"
        ));
        assert!(glob_matches(".env.*", ".env.local"));
        assert!(!glob_matches(".env.*", ".env"));
        assert!(glob_matches("**/.git/config", "c:/repo/.git/config"));
        assert!(glob_matches("**/.git/config", ".git/config"));
        assert!(glob_matches(
            "**/.claude/rules/**/*.md",
            "/r/.claude/rules/a/b/x.md"
        ));
        assert!(glob_matches(
            "**/.claude/rules/**/*.md",
            "/r/.claude/rules/x.md"
        ));
        assert!(!glob_matches(
            "**/.claude/agents/*.md",
            "/r/.claude/agents/a/x.md"
        ));
        assert!(glob_matches("tsconfig.?ase.json", "tsconfig.base.json"));
    }
}
