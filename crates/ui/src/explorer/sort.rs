//! The order of the explorer's items. Follows VS Code 1.150.0's `FileSorter`
//! (`src/vs/workbench/contrib/files/browser/views/explorerViewer.ts`) and
//! `src/vs/base/common/comparers.ts` (MIT, Copyright (c) Microsoft Corporation).
//!
//! VS Code compares names with `Intl.Collator(undefined, { numeric: true })`. Here that is
//! approximated as ICU's root collation does it: runs of digits by value; spaces, then
//! punctuation in ICU's order, then digits, then letters, case ignored; then lower case before
//! upper case; then the shorter name first.

use std::cmp::Ordering;
use std::time::SystemTime;

use settings::{Lexicographic, SortOrder};

/// What the sorter needs to know of an item.
#[derive(Debug, Clone, Copy)]
pub struct SortItem<'a> {
    pub name: &'a str,
    pub is_folder: bool,
    pub modified: Option<SystemTime>,
    /// A file that other files are nested under.
    pub has_nests: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SortOptions {
    pub order: SortOrder,
    pub lexicographic: Lexicographic,
    pub reverse: bool,
}

impl Default for SortOptions {
    fn default() -> Self {
        Self {
            order: SortOrder::Default,
            lexicographic: Lexicographic::Default,
            reverse: false,
        }
    }
}

/// `FileSorter.compare`.
pub fn compare(a: &SortItem, b: &SortItem, options: SortOptions) -> Ordering {
    let (a, b) = if options.reverse { (b, a) } else { (a, b) };
    let names = |a: &str, b: &str| compare_names(a, b, options.lexicographic);
    let folders_first = b.is_folder.cmp(&a.is_folder);
    match options.order {
        SortOrder::Type => {
            if a.is_folder != b.is_folder {
                return folders_first;
            }
            if a.is_folder {
                return names(a.name, b.name);
            }
        }
        SortOrder::FilesFirst => {
            if a.is_folder != b.is_folder {
                return folders_first.reverse();
            }
        }
        SortOrder::FoldersNestsFiles => {
            if a.is_folder != b.is_folder {
                return folders_first;
            }
            if a.has_nests != b.has_nests {
                return b.has_nests.cmp(&a.has_nests);
            }
        }
        SortOrder::Mixed => {}
        SortOrder::Default | SortOrder::Modified => {
            if a.is_folder != b.is_folder {
                return folders_first;
            }
        }
    }
    match options.order {
        SortOrder::Type => compare_extensions(a.name, b.name, options.lexicographic),
        SortOrder::Modified if a.modified != b.modified => {
            // The newest first; one without a time after.
            match (a.modified, b.modified) {
                (Some(x), Some(y)) if x < y => Ordering::Greater,
                _ => Ordering::Less,
            }
        }
        _ => names(a.name, b.name),
    }
}

/// `compareFileNamesDefault`, `Upper`, `Lower` and `Unicode`.
pub fn compare_names(a: &str, b: &str, lexicographic: Lexicographic) -> Ordering {
    match lexicographic {
        Lexicographic::Default => collate(a, b),
        Lexicographic::Upper => case_upper_first(a, b).then_with(|| collate(a, b)),
        Lexicographic::Lower => case_upper_first(a, b).reverse().then_with(|| collate(a, b)),
        Lexicographic::Unicode => utf16(a).cmp(utf16(b)),
    }
}

/// `compareFileExtensionsDefault` and the like: the extension, case ignored, then the name.
pub fn compare_extensions(a: &str, b: &str, lexicographic: Lexicographic) -> Ordering {
    let (x, y) = (extension(a), extension(b));
    if lexicographic == Lexicographic::Unicode {
        let (x, y) = (x.to_lowercase(), y.to_lowercase());
        return utf16(&x)
            .cmp(utf16(&y))
            .then_with(|| utf16(a).cmp(utf16(b)));
    }
    let by_extension = collate_primary(x, y).then_with(|| x.len().cmp(&y.len()));
    let by_case = match lexicographic {
        Lexicographic::Upper => case_upper_first(a, b),
        Lexicographic::Lower => case_upper_first(a, b).reverse(),
        _ => Ordering::Equal,
    };
    by_extension.then(by_case).then_with(|| collate(a, b))
}

/// `extractExtension`: what comes after the last dot, unless the name starts with a dot.
fn extension(name: &str) -> &str {
    match name.rfind('.') {
        Some(dot) if dot > 0 && !name.starts_with('.') => &name[dot + 1..],
        _ => "",
    }
}

fn utf16(text: &str) -> impl Iterator<Item = u16> + '_ {
    text.encode_utf16()
}

/// `compareCaseUpperFirst`: a name that starts in upper case before one that starts in lower case.
fn case_upper_first(a: &str, b: &str) -> Ordering {
    let starts = |text: &str| {
        let c = text.chars().next();
        (
            c.is_some_and(char::is_uppercase),
            c.is_some_and(char::is_lowercase),
        )
    };
    match (starts(a), starts(b)) {
        ((true, _), (_, true)) => Ordering::Less,
        ((_, true), (true, _)) => Ordering::Greater,
        _ => Ordering::Equal,
    }
}

/// The numeric collator with its case level, and the shorter name first when still equal
/// (`compareAndDisambiguateByLength`).
fn collate(a: &str, b: &str) -> Ordering {
    collate_primary(a, b)
        .then_with(|| case_level(a, b))
        .then_with(|| a.len().cmp(&b.len()))
}

/// Case ignored, digits by value.
fn collate_primary(a: &str, b: &str) -> Ordering {
    let (mut a, mut b) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (a.peek().copied(), b.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                let (x, y) = (digits(&mut a), digits(&mut b));
                let (x, y) = (x.trim_start_matches('0'), y.trim_start_matches('0'));
                let order = x.len().cmp(&y.len()).then_with(|| x.cmp(y));
                if order != Ordering::Equal {
                    return order;
                }
            }
            (Some(x), Some(y)) => {
                let order = weight(x).cmp(&weight(y));
                if order != Ordering::Equal {
                    return order;
                }
                a.next();
                b.next();
            }
        }
    }
}

fn digits(chars: &mut std::iter::Peekable<std::str::Chars>) -> String {
    let mut digits = String::new();
    while let Some(c) = chars.peek().filter(|c| c.is_ascii_digit()) {
        digits.push(*c);
        chars.next();
    }
    digits
}

/// ICU's root order of the punctuation and symbols of ASCII.
const PUNCTUATION: &str = "_-,;:!?.'\"()[]{}@*/\\&#%`^+<=>|~$";

/// The primary weight of a character: its group, then its place in the group.
fn weight(c: char) -> (u8, u32) {
    if c.is_whitespace() {
        (0, c as u32)
    } else if let Some(at) = PUNCTUATION.find(c) {
        (1, at as u32)
    } else if c.is_ascii_digit() {
        (3, c as u32)
    } else if c.is_alphabetic() {
        let lower = c.to_lowercase().next().unwrap_or(c);
        (4, lower as u32)
    } else {
        (2, c as u32)
    }
}

/// The first difference of case decides: lower case first.
fn case_level(a: &str, b: &str) -> Ordering {
    for (x, y) in a.chars().zip(b.chars()) {
        if x != y && x.to_lowercase().eq(y.to_lowercase()) {
            return if x.is_lowercase() {
                Ordering::Less
            } else {
                Ordering::Greater
            };
        }
    }
    Ordering::Equal
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    /// A name that ends in `/` is a folder's.
    fn item(name: &str) -> SortItem<'_> {
        SortItem {
            name: name.trim_end_matches('/'),
            is_folder: name.ends_with('/'),
            modified: None,
            has_nests: false,
        }
    }

    fn label(item: &SortItem) -> String {
        let slash = if item.is_folder { "/" } else { "" };
        format!("{}{slash}", item.name)
    }

    fn sorted(names: &[&str], options: SortOptions) -> Vec<String> {
        let mut items: Vec<_> = names.iter().map(|name| item(name)).collect();
        items.sort_by(|a, b| compare(a, b, options));
        items.iter().map(label).collect()
    }

    fn with(order: SortOrder, lexicographic: Lexicographic) -> SortOptions {
        SortOptions {
            order,
            lexicographic,
            reverse: false,
        }
    }

    #[test]
    fn default_puts_folders_first_and_numbers_by_value() {
        let names = ["b.txt", "file10.rs", "src/", "A.md", "file9.rs", ".git/"];
        assert_eq!(
            sorted(&names, SortOptions::default()),
            [".git/", "src/", "A.md", "b.txt", "file9.rs", "file10.rs"]
        );
    }

    #[test]
    fn names_compare_as_vscodes_collator() {
        let names = ["ax", "1x", ".x", "-x", "_x", "A.txt", "a.txt"];
        assert_eq!(
            sorted(&names, SortOptions::default()),
            ["_x", "-x", ".x", "1x", "a.txt", "A.txt", "ax"]
        );
    }

    #[test]
    fn lexicographic_options() {
        let names = ["b", "a", "B", "A"];
        assert_eq!(
            sorted(&names, with(SortOrder::Default, Lexicographic::Upper)),
            ["A", "B", "a", "b"]
        );
        assert_eq!(
            sorted(&names, with(SortOrder::Default, Lexicographic::Lower)),
            ["a", "b", "A", "B"]
        );
        assert_eq!(
            sorted(&names, with(SortOrder::Default, Lexicographic::Unicode)),
            ["A", "B", "a", "b"]
        );
    }

    #[test]
    fn sort_orders() {
        let names = ["b.rs", "z/", "a.txt", "c.md", "a/", ".gitignore"];
        assert_eq!(
            sorted(&names, with(SortOrder::Mixed, Lexicographic::Default)),
            [".gitignore", "a/", "a.txt", "b.rs", "c.md", "z/"]
        );
        assert_eq!(
            sorted(&names, with(SortOrder::FilesFirst, Lexicographic::Default)),
            [".gitignore", "a.txt", "b.rs", "c.md", "a/", "z/"]
        );
        assert_eq!(
            sorted(&names, with(SortOrder::Type, Lexicographic::Default)),
            ["a/", "z/", ".gitignore", "c.md", "b.rs", "a.txt"]
        );
        let reverse = SortOptions {
            reverse: true,
            ..SortOptions::default()
        };
        assert_eq!(
            sorted(&names, reverse),
            ["c.md", "b.rs", "a.txt", ".gitignore", "z/", "a/"]
        );
    }

    #[test]
    fn modified_puts_the_newest_first() {
        let start = SystemTime::UNIX_EPOCH;
        let at = |name, seconds| SortItem {
            modified: Some(start + Duration::from_secs(seconds)),
            ..item(name)
        };
        let mut items = [at("old", 1), at("new", 3), at("dir/", 0), at("mid", 2)];
        let options = with(SortOrder::Modified, Lexicographic::Default);
        items.sort_by(|a, b| compare(a, b, options));
        let names: Vec<_> = items.iter().map(label).collect();
        assert_eq!(names, ["dir/", "new", "mid", "old"]);
    }

    #[test]
    fn folders_nests_files_puts_files_with_nests_first() {
        let nest = |name| SortItem {
            has_nests: true,
            ..item(name)
        };
        let mut items = [item("a.js"), nest("b.ts"), item("src/")];
        let options = with(SortOrder::FoldersNestsFiles, Lexicographic::Default);
        items.sort_by(|a, b| compare(a, b, options));
        let names: Vec<_> = items.iter().map(label).collect();
        assert_eq!(names, ["src/", "b.ts", "a.js"]);
    }
}
