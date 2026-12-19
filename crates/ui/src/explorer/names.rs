//! What the explorer says of a name typed for a new or renamed file or folder. Ports VS Code
//! 1.150.0's `validateFileName` and `getWellFormedFileName` (`contrib/files/browser/
//! fileActions.ts`) and `isValidBasename` (`base/common/extpath.ts`), with the tests of
//! `extpath.test.ts`. (MIT, Copyright (c) Microsoft Corporation.)

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    /// The name cannot be used.
    Error,
    /// The name can be used, but may not be what was meant.
    Warning,
}

/// What is said of a name. `**` marks the bold parts, as VS Code's markdown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    pub text: String,
    pub severity: Severity,
}

/// The name as it is used: without tabs around it or slashes at its end.
pub fn well_formed(name: &str) -> &str {
    name.trim_matches('\t').trim_end_matches(['/', '\\'])
}

/// What is wrong with `name`, typed for an item whose name was `original` (empty for a new one),
/// next to items `exists` knows. `None` when nothing is.
pub fn validate(
    name: &str,
    original: &str,
    exists: impl Fn(&str) -> bool,
    windows: bool,
) -> Option<Message> {
    let name = well_formed(name);
    let error = |text: String| {
        Some(Message {
            text,
            severity: Severity::Error,
        })
    };
    if name.trim().is_empty() {
        return error("A file or folder name must be provided.".into());
    }
    if name.starts_with(['/', '\\']) {
        return error("A file or folder name cannot start with a slash.".into());
    }
    if name != original && exists(name) {
        return error(format!(
            "A file or folder **{name}** already exists at this location. Please choose a \
             different name."
        ));
    }
    let parts: Vec<&str> = name
        .split(['/', '\\'])
        .filter(|part| !part.is_empty())
        .collect();
    if parts.iter().any(|part| !is_valid_basename(part, windows)) {
        let escaped = name.replace('*', "\\*");
        return error(format!(
            "The name **{}** is not valid as a file or folder name. Please choose a different \
             name.",
            trim_long_name(&escaped)
        ));
    }
    if parts
        .iter()
        .any(|part| part.starts_with(char::is_whitespace) || part.ends_with(char::is_whitespace))
    {
        return Some(Message {
            text: "Leading or trailing whitespace detected in file or folder name.".into(),
            severity: Severity::Warning,
        });
    }
    None
}

fn trim_long_name(name: &str) -> String {
    if name.encode_utf16().count() > 255 {
        format!("{}...", name.chars().take(255).collect::<String>())
    } else {
        name.to_owned()
    }
}

/// `isValidBasename`
pub fn is_valid_basename(name: &str, windows: bool) -> bool {
    if name.trim().is_empty() {
        return false;
    }
    let invalid: &[char] = if windows {
        &['\\', '/', ':', '*', '?', '"', '<', '>', '|']
    } else {
        &['/']
    };
    if name.contains(invalid) {
        return false;
    }
    if windows && is_forbidden_on_windows(name) {
        return false;
    }
    if name == "." || name == ".." {
        return false;
    }
    if windows && name.ends_with('.') {
        return false;
    }
    if windows && name.len() != name.trim().len() {
        return false;
    }
    name.encode_utf16().count() <= 255
}

/// `WINDOWS_FORBIDDEN_NAMES`: `^(con|prn|aux|clock\$|nul|lpt[0-9]|com[0-9])(\.(.*?))?$`, without
/// case.
fn is_forbidden_on_windows(name: &str) -> bool {
    let lower = name.to_lowercase();
    let stem = lower
        .split_once('.')
        .map_or(lower.as_str(), |(stem, _)| stem);
    let numbered = |prefix: &str| {
        stem.strip_prefix(prefix)
            .is_some_and(|rest| rest.len() == 1 && rest.chars().all(|c| c.is_ascii_digit()))
    };
    matches!(stem, "con" | "prn" | "aux" | "clock$" | "nul") || numbered("lpt") || numbered("com")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `extpath.test.ts`, "isValidBasename".
    #[test]
    fn valid_basenames() {
        assert!(!is_valid_basename("", true));
        assert!(is_valid_basename("test.txt", true));
        assert!(!is_valid_basename("/test.txt", true));
        assert!(!is_valid_basename("\\test.txt", true));
        assert!(!is_valid_basename("aux", true));
        assert!(!is_valid_basename("Aux", true));
        assert!(!is_valid_basename("LPT0", true));
        assert!(!is_valid_basename("aux.txt", true));
        assert!(!is_valid_basename("com0.abc", true));
        assert!(is_valid_basename("LPT00", true));
        assert!(is_valid_basename("aux1", true));
        assert!(is_valid_basename("aux1.txt", true));
        assert!(is_valid_basename("aux1.aux.txt", true));
        assert!(!is_valid_basename("test.txt.", true));
        assert!(!is_valid_basename("test.txt..", true));
        assert!(!is_valid_basename("test.txt ", true));
        assert!(!is_valid_basename("test.txt\t", true));
        assert!(!is_valid_basename("tes:t.txt", true));
        assert!(!is_valid_basename("tes\"t.txt", true));
        assert!(is_valid_basename("\\test.txt", false));
    }

    fn says(name: &str, original: &str) -> Option<(Severity, String)> {
        let exists = |name: &str| name.eq_ignore_ascii_case("taken.txt");
        validate(name, original, exists, true).map(|message| (message.severity, message.text))
    }

    #[test]
    fn what_is_said_of_a_name() {
        assert_eq!(says("new.txt", ""), None);
        assert_eq!(says("a/b/new.txt", ""), None);
        assert_eq!(
            says("  ", ""),
            Some((
                Severity::Error,
                "A file or folder name must be provided.".into()
            ))
        );
        assert_eq!(
            says("/x", ""),
            Some((
                Severity::Error,
                "A file or folder name cannot start with a slash.".into()
            ))
        );
        assert_eq!(
            says("Taken.txt", ""),
            Some((
                Severity::Error,
                "A file or folder **Taken.txt** already exists at this location. Please choose \
                 a different name."
                    .into()
            ))
        );
        // Its own name, as when only the case changes.
        assert_eq!(says("Taken.txt", "Taken.txt"), None);
        assert_eq!(
            says("a*?.txt", ""),
            Some((
                Severity::Error,
                "The name **a\\*?.txt** is not valid as a file or folder name. Please choose a \
                 different name."
                    .into()
            ))
        );
        // Windows refuses whitespace around a name; elsewhere it is a warning.
        assert_eq!(says(" lead.txt", "").unwrap().0, Severity::Error);
        let warning = validate(" lead.txt", "", |_| false, false).unwrap();
        assert_eq!(warning.severity, Severity::Warning);
        assert_eq!(
            warning.text,
            "Leading or trailing whitespace detected in file or folder name."
        );
        // Slashes at the end and tabs around do not count.
        assert_eq!(says("\tdir/", ""), None);
    }
}
