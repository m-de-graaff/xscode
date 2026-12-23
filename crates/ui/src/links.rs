//! Where a link of a Markdown preview goes, from VS Code 1.150.0's
//! `extensions/markdown-language-features/src/util/openDocumentLink.ts` (MIT, Copyright (c)
//! Microsoft Corporation).

use std::path::{Path, PathBuf};

use buffer::{Position, Selection};
use percent_encoding::percent_decode_str;

use crate::pictures::path_of;

/// What a link leads to, before it is known whether a file or a folder is there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// An address for the browser or the mail program.
    External(String),
    Path {
        path: PathBuf,
        /// What is after the `#`.
        fragment: Option<String>,
    },
}

/// `getAbsoluteUri`: the scheme of a link that is a whole address. A Windows path has none.
pub fn scheme(href: &str) -> Option<String> {
    let (scheme, rest) = href.split_once(':')?;
    let mut letters = scheme.chars();
    let valid = letters.next().is_some_and(|c| c.is_ascii_alphabetic())
        && letters.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '.' | '-'));
    let drive = scheme.len() == 1 && rest.starts_with(['/', '\\']);
    (valid && !drive).then(|| scheme.to_ascii_lowercase())
}

/// `resolveDocumentLink`: what the link of a document leads to. `None`: a scheme that is not
/// opened from a preview, or a path with nothing to be relative to.
pub fn resolve(href: &str, document: Option<&Path>, root: Option<&Path>) -> Option<Target> {
    match scheme(href).as_deref() {
        Some("http" | "https" | "mailto") => return Some(Target::External(href.to_owned())),
        Some("file") | None => {}
        Some(_) => return None,
    }
    let fragment = href
        .split_once('#')
        .map(|(_, fragment)| {
            percent_decode_str(fragment)
                .decode_utf8_lossy()
                .into_owned()
        })
        .filter(|fragment| !fragment.is_empty());
    // A file that was never saved is at the top of the open folder.
    let nowhere = root.map(|root| root.join("Untitled"));
    let path = path_of(href, document.or(nowhere.as_deref()), root)?;
    Some(Target::Path { path, fragment })
}

/// `getSelectionFromLocationFragment`: `L12`, `12,3` or `L12-L14` as what it selects.
pub fn selection_of(fragment: &str) -> Option<Selection> {
    let place = |text: &str| -> Option<(usize, Option<usize>)> {
        let number = |digits: &str| {
            let digits = Some(digits).filter(|digits| !digits.is_empty())?;
            digits
                .chars()
                .all(|c| c.is_ascii_digit())
                .then(|| digits.parse().ok())?
        };
        let text = text.strip_prefix(['L', 'l']).unwrap_or(text);
        match text.split_once(',') {
            Some((line, column)) => Some((number(line)?, Some(number(column)?))),
            None => Some((number(text)?, None)),
        }
    };
    let (start, end) = match fragment.split_once('-') {
        Some((start, end)) => (place(start)?, Some(place(end)?)),
        None => (place(fragment)?, None),
    };
    let position = |(line, column): (usize, Option<usize>)| {
        (line > 0).then(|| Position::new(line, column.unwrap_or(1).max(1)))
    };
    let start = position(start)?;
    let end = match end {
        Some(end) => position(end)?,
        None => start,
    };
    Some(Selection::new(start.min(end), start.max(end)))
}

#[cfg(test)]
mod tests {
    use super::*;

    // `openDocumentLink.test.ts`

    #[test]
    fn recognizes_absolute_links_without_treating_relative_links_as_uris() {
        assert_eq!(
            scheme("https://github.com/microsoft/vscode/issues/123").as_deref(),
            Some("https")
        );
        assert_eq!(
            scheme("agent-host-session://copilotcli/session-id?chat=chat-id").as_deref(),
            Some("agent-host-session")
        );
        assert_eq!(
            scheme("file:///workspace/readme.md").as_deref(),
            Some("file")
        );
        assert_eq!(scheme("C:/workspace/readme.md"), None);
        assert_eq!(scheme(r"C:\workspace\readme.md"), None);
        assert_eq!(scheme("./readme.md"), None);
    }

    #[test]
    fn converts_link_positions_and_ranges_to_selections() {
        let select = |fragment: &str| {
            selection_of(fragment).map(|selection| {
                let (anchor, head) = (selection.anchor, selection.head);
                [anchor.line, anchor.column, head.line, head.column]
            })
        };
        assert_eq!(select("4,5"), Some([4, 5, 4, 5]));
        assert_eq!(select("L6,7-L8,9"), Some([6, 7, 8, 9]));
        assert_eq!(select("12"), Some([12, 1, 12, 1]));
        assert_eq!(select("l12-14"), Some([12, 1, 14, 1]));
        // Backwards.
        assert_eq!(select("L8,9-L6,7"), Some([6, 7, 8, 9]));
        assert_eq!(select("L0"), None);
        assert_eq!(select("L3-L0"), None);
        assert_eq!(select("usage"), None);
        assert_eq!(select("L1,"), None);
    }

    #[test]
    fn resolves_absolute_external_links() {
        let document = Path::new("/workspace/readme.md");
        let href = "https://example.com/docs#section";
        assert_eq!(
            resolve(href, Some(document), None),
            Some(Target::External(href.to_owned()))
        );
        assert_eq!(resolve("vscode:extension/a", Some(document), None), None);
    }

    // `urlToUri.test.ts`: "Absolute File" and "Relative File". Its addresses of the web are not
    // changed at all here.

    #[test]
    fn a_file_is_relative_to_the_document() {
        let root = Path::new(if cfg!(windows) { r"C:\root" } else { "/root" });
        let document = root.join("home").join("readme.md");
        let path = |href: &str| match resolve(href, Some(&document), Some(root)) {
            Some(Target::Path { path, fragment }) => (path, fragment),
            other => panic!("{other:?}"),
        };
        let absolute = if cfg!(windows) {
            "file:///C:/root/test.txt"
        } else {
            "file:///root/test.txt"
        };
        assert_eq!(path(absolute), (root.join("test.txt"), None));
        assert_eq!(
            path("./file.ext"),
            (document.with_file_name("file.ext"), None)
        );
        assert_eq!(
            path("../a%20b.md#caf%C3%A9"),
            (root.join("a b.md"), Some("café".to_owned()))
        );
        assert_eq!(path("/docs/#"), (root.join("docs"), None));
    }
}
