//! What the explorer says of a name typed for a new or renamed file or folder, and the name a
//! pasted copy gets. Ports VS Code 1.150.0's `validateFileName`, `getWellFormedFileName` and
//! `incrementFileName` (`contrib/files/browser/fileActions.ts`) and `isValidBasename`
//! (`base/common/extpath.ts`), with the tests of `extpath.test.ts` and `fileActions.test.ts`.
//! (MIT, Copyright (c) Microsoft Corporation.)

use settings::IncrementalNaming;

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

/// `Constants.MAX_SAFE_SMALL_INTEGER`: larger numbers get `.1` (or ` copy`) after them instead.
const MAX_NUMBER: u64 = 1 << 30;

/// `incrementFileName`: the next name for a copy, `simple` (`a copy.txt`, `a copy 2.txt`) or
/// `smart` (`a.1.txt`, `a.2.txt`).
pub fn increment_name(name: &str, is_folder: bool, naming: IncrementalNaming) -> String {
    if naming == IncrementalNaming::Simple {
        return increment_simple(name, is_folder);
    }
    increment_smart(name, is_folder)
}

/// A number as JavaScript's `parseInt` reads it, `None` when it is too large to count on.
fn number(digits: &str) -> Option<u64> {
    digits
        .parse::<u64>()
        .ok()
        .filter(|number| *number < MAX_NUMBER)
}

/// The number one higher, as long as the digits were (`009` gives `010`).
fn next(digits: &str, number: u64) -> String {
    format!("{:0width$}", number + 1, width = digits.len())
}

/// `path.extname`: from the last dot, unless the name starts with its only dot.
fn extname(name: &str) -> &str {
    match name.rfind('.') {
        Some(0) | None => "",
        Some(_) if name == ".." => "",
        Some(dot) => &name[dot..],
    }
}

fn increment_simple(name: &str, is_folder: bool) -> String {
    let ext = if is_folder { "" } else { extname(name) };
    let prefix = &name[..name.len() - ext.len()];
    // `^(.+ copy)( \d+)?$`
    let copied = |head: &str| head.len() > " copy".len() && head.ends_with(" copy");
    if let Some((head, digits)) = prefix.rsplit_once(' ')
        && !digits.is_empty()
        && digits.bytes().all(|b| b.is_ascii_digit())
        && copied(head)
    {
        return match digits.parse::<u64>().ok() {
            Some(0) => format!("{head}{ext}"),
            Some(n) if n < MAX_NUMBER => format!("{head} {}{ext}", n + 1),
            _ => format!("{head} {digits} copy{ext}"),
        };
    }
    if copied(prefix) {
        return format!("{prefix} 2{ext}");
    }
    format!("{prefix} copy{ext}")
}

fn is_separator(c: char) -> bool {
    matches!(c, '.' | '-' | '_')
}

/// The end of the run of digits that starts at `start`.
fn digits_end(name: &str, start: usize) -> usize {
    name[start..]
        .find(|c: char| !c.is_ascii_digit())
        .map_or(name.len(), |end| start + end)
}

/// Where each run of digits starts.
fn digit_runs(name: &str) -> impl Iterator<Item = usize> + '_ {
    let bytes = name.as_bytes();
    (0..bytes.len())
        .filter(move |&i| bytes[i].is_ascii_digit() && (i == 0 || !bytes[i - 1].is_ascii_digit()))
}

fn increment_smart(name: &str, is_folder: bool) -> String {
    let last_dot = name.rfind('.');
    if !is_folder {
        // `(.*[.-_])(\d+)(\..*)$`: file.1.txt => file.2.txt
        for start in (1..name.len()).rev() {
            if !name.is_char_boundary(start)
                || !name[..start].ends_with(is_separator)
                || !name[start..].starts_with(|c: char| c.is_ascii_digit())
            {
                continue;
            }
            let end = digits_end(name, start);
            if name[end..].starts_with('.') {
                let (head, digits, tail) = (&name[..start], &name[start..end], &name[end..]);
                return match number(digits) {
                    Some(n) => format!("{head}{}{tail}", next(digits, n)),
                    None => format!("{head}{digits}.1{tail}"),
                };
            }
        }
        // `(\d+)([.-_].*)(\..*)$`: 1.file.txt => 2.file.txt
        for start in digit_runs(name) {
            let end = digits_end(name, start);
            if name[end..].starts_with(is_separator) && name[end + 1..].contains('.') {
                let dot = end + 1 + name[end + 1..].rfind('.').unwrap_or(0);
                let (head, digits) = (&name[..start], &name[start..end]);
                let (middle, ext) = (&name[end..dot], &name[dot..]);
                return match number(digits) {
                    Some(n) => format!("{head}{}{middle}{ext}", next(digits, n)),
                    None => format!("{head}{digits}{middle}.1{ext}"),
                };
            }
        }
        // `(\d+)(\..*)$`: 1.txt => 2.txt
        for start in digit_runs(name) {
            let end = digits_end(name, start);
            if name[end..].starts_with('.') {
                let (head, digits, tail) = (&name[..start], &name[start..end], &name[end..]);
                return match number(digits) {
                    Some(n) => format!("{head}{}{tail}", next(digits, n)),
                    None => format!("{head}{digits}.1{tail}"),
                };
            }
        }
        // file.txt => file.1.txt
        if let Some(dot) = last_dot {
            return format!("{}.1{}", &name[..dot], &name[dot..]);
        }
        // 123 => 124, file1 => file2
        let start = name.trim_end_matches(|c: char| c.is_ascii_digit()).len();
        if start < name.len() {
            let (head, digits) = name.split_at(start);
            return match number(digits) {
                Some(n) => format!("{head}{}", next(digits, n)),
                None => format!("{head}{digits}.1"),
            };
        }
        // file => file1
        return format!("{name}1");
    }
    // folder.1 => folder.2
    let start = name.trim_end_matches(|c: char| c.is_ascii_digit()).len();
    if start < name.len() {
        let (head, digits) = name.split_at(start);
        return match number(digits) {
            Some(n) => format!("{head}{}", next(digits, n)),
            None => format!("{head}{digits}.1"),
        };
    }
    // 1.folder => 2.folder
    let end = name.len() - name.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    if end > 0 {
        let (digits, tail) = name.split_at(end);
        return match number(digits) {
            Some(n) => format!("{}{tail}", next(digits, n)),
            None => format!("{digits}{tail}.1"),
        };
    }
    format!("{name}.1")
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

    /// `fileActions.test.ts`, every "Increment file name" and "Increment folder name" test.
    #[test]
    fn copies_are_named_as_in_vscode() {
        use IncrementalNaming::{Simple, Smart};
        let cases = [
            ("test.js", false, Simple, "test copy.js"),
            ("test copy.js", false, Simple, "test copy 2.js"),
            ("test copy 005.js", false, Simple, "test copy 6.js"),
            (
                "test copy 9007199254740992.js",
                false,
                Simple,
                "test copy 9007199254740992 copy.js",
            ),
            ("copy.js", false, Simple, "copy copy.js"),
            ("copy 2.js", false, Simple, "copy 2 copy.js"),
            ("test", false, Simple, "test copy"),
            ("test.", false, Simple, "test copy."),
            (".test", false, Simple, ".test copy"),
            ("..test", false, Simple, ". copy.test"),
            ("test copy 5", false, Simple, "test copy 6"),
            ("test", true, Simple, "test copy"),
            ("test copy", true, Simple, "test copy 2"),
            ("test copy 005", true, Simple, "test copy 6"),
            (
                "test copy 9007199254740992",
                true,
                Simple,
                "test copy 9007199254740992 copy",
            ),
            ("copy", true, Simple, "copy copy"),
            ("copy 2", true, Simple, "copy 2 copy"),
            ("test.js", true, Simple, "test.js copy"),
            ("test.js copy 5", true, Simple, "test.js copy 6"),
            ("test copy 0", true, Simple, "test copy"),
            ("test copy 1", true, Simple, "test copy 2"),
            ("test.js", false, Smart, "test.1.js"),
            ("test", true, Smart, "test.1"),
            ("test.1.js", false, Smart, "test.2.js"),
            ("test.001.js", false, Smart, "test.002.js"),
            ("test.009.js", false, Smart, "test.010.js"),
            ("test-1.js", false, Smart, "test-2.js"),
            ("test-001.js", false, Smart, "test-002.js"),
            ("test-099.js", false, Smart, "test-100.js"),
            ("test_1.js", false, Smart, "test_2.js"),
            ("test.1", true, Smart, "test.2"),
            ("test.001", true, Smart, "test.002"),
            ("test-1", true, Smart, "test-2"),
            ("test_1", true, Smart, "test_2"),
            (
                "test.9007199254740992.js",
                false,
                Smart,
                "test.9007199254740992.1.js",
            ),
            (
                "test.9007199254740992",
                true,
                Smart,
                "test.9007199254740992.1",
            ),
            ("1.test.js", false, Smart, "2.test.js"),
            ("1.js", false, Smart, "2.js"),
            ("9007199254740992.js", false, Smart, "9007199254740992.1.js"),
            ("001.test.js", false, Smart, "002.test.js"),
            ("1-test.js", false, Smart, "2-test.js"),
            ("1_test.js", false, Smart, "2_test.js"),
            (
                "9007199254740992.test.js",
                false,
                Smart,
                "9007199254740992.test.1.js",
            ),
            ("001004", false, Smart, "001005"),
            ("9007199254740992", false, Smart, "9007199254740992.1"),
            ("file", false, Smart, "file1"),
            ("file1", false, Smart, "file2"),
            (
                "file9007199254740992",
                false,
                Smart,
                "file9007199254740992.1",
            ),
            ("1.test", true, Smart, "2.test"),
            (
                "9007199254740992.test",
                true,
                Smart,
                "9007199254740992.test.1",
            ),
            ("001.test", true, Smart, "002.test"),
            ("1-test", true, Smart, "2-test"),
        ];
        for (name, is_folder, naming, expected) in cases {
            assert_eq!(increment_name(name, is_folder, naming), expected, "{name}");
        }
    }
}
