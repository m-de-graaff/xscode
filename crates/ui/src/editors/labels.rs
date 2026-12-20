//! What a tab reads: its file's name, and where the file is when another tab has the same name.
//! Ported from VS Code 1.150.0 (MIT, Copyright (c) Microsoft Corporation):
//! `src/vs/base/common/labels.ts` (`shorten`),
//! `src/vs/workbench/browser/parts/editor/multiEditorTabsControl.ts` (`computeTabLabels`,
//! `shortenTabLabels`) and `src/vs/workbench/services/untitled/common/untitledTextEditorModel.ts`
//! (the name of an untitled file from its first line). The tests of `shorten` are those of
//! `src/vs/base/test/common/labels.test.ts`, `shorten - windows`.

use std::collections::HashMap;

use settings::LabelFormat;

const ELLIPSIS: &str = "\u{2026}";
const UNC: &str = "\\\\";
const HOME: &str = "~";

/// For each path, the shortest part of it that no other path has, with `…` where parts were left
/// out. `None` stays `None`; an empty path is `.` and a separator.
pub fn shorten(paths: &[Option<String>], separator: char) -> Vec<Option<String>> {
    let mut shortened = vec![None; paths.len()];
    for (index, original) in paths.iter().enumerate() {
        let Some(original) = original else {
            continue;
        };
        let mut sep = separator.to_string();
        if original.is_empty() {
            shortened[index] = Some(format!(".{sep}"));
            continue;
        }
        let mut found = true;
        // The root, a UNC host or `~` is put back in front later.
        let (mut prefix, mut trimmed) = (String::new(), original.as_str());
        if let Some(at) = url_scheme_end(trimmed) {
            prefix = trimmed[..at].to_owned();
            trimmed = &trimmed[at..];
            sep = "/".into();
        } else if let Some(rest) = trimmed.strip_prefix(UNC) {
            prefix = UNC.into();
            trimmed = rest;
        } else if let Some(rest) = trimmed.strip_prefix(sep.as_str()) {
            prefix.clone_from(&sep);
            trimmed = rest;
        } else if let Some(rest) = trimmed.strip_prefix(HOME) {
            prefix = HOME.into();
            trimmed = rest;
        }
        let segments: Vec<&str> = trimmed.split(sep.as_str()).collect();
        let mut length = 1;
        while found && length <= segments.len() {
            let mut start = segments.len() - length;
            loop {
                found = false;
                let mut subpath = segments[start..start + length].join(&sep);
                for (other_index, other) in paths.iter().enumerate() {
                    if found {
                        break;
                    }
                    let Some(other) = other else { continue };
                    if other_index == index || other.is_empty() || !other.contains(&subpath) {
                        continue;
                    }
                    let subpath_ends = start + length == segments.len();
                    // With a separator in front, `x` is a folder and not the end of a name.
                    let with_sep = if start > 0 && other.contains(sep.as_str()) {
                        format!("{sep}{subpath}")
                    } else {
                        subpath.clone()
                    };
                    found = !subpath_ends || other.ends_with(&with_sep);
                }
                if !found {
                    let mut result = String::new();
                    let (mut start, mut length) = (start, length);
                    // The drive or the root stays.
                    if segments[0].ends_with(':') || !prefix.is_empty() {
                        if start == 1 {
                            start = 0;
                            length += 1;
                            subpath = format!("{}{sep}{subpath}", segments[0]);
                        }
                        if start > 0 {
                            result = format!("{}{sep}", segments[0]);
                        }
                        result = format!("{prefix}{result}");
                    }
                    if start > 0 {
                        result = format!("{result}{ELLIPSIS}{sep}");
                    }
                    result.push_str(&subpath);
                    if start + length < segments.len() {
                        if start + length == segments.len() - 1
                            && segments.last().is_some_and(|last| last.is_empty())
                        {
                            result.push_str(&sep);
                        } else {
                            result = format!("{result}{sep}{ELLIPSIS}");
                        }
                    }
                    shortened[index] = Some(result);
                }
                if !found || start == 0 {
                    break;
                }
                start -= 1;
            }
            length += 1;
        }
        if found {
            shortened[index] = Some(original.clone());
        }
    }
    shortened
}

/// Where `scheme://` ends, as `/^[^:/\\?#]+?:\/\//`.
fn url_scheme_end(path: &str) -> Option<usize> {
    let colon = path.find(':')?;
    let scheme = &path[..colon];
    let valid = !scheme.is_empty() && !scheme.contains(['/', '\\', '?', '#']);
    (valid && path[colon..].starts_with("://")).then_some(colon + 3)
}

/// A tab's file: its name, and the folder it is in at three lengths. A file without a folder,
/// such as an untitled one, has none.
#[derive(Debug, Clone, PartialEq)]
pub struct LabelInput {
    pub name: String,
    /// The name of the folder.
    pub short: Option<String>,
    /// The folder relative to the open one.
    pub medium: Option<String>,
    /// The folder's full path.
    pub long: Option<String>,
}

/// What a tab reads: the name, and after it in a lighter color the description.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TabLabel {
    pub name: String,
    pub description: String,
}

/// `computeTabLabels`: with `workbench.editor.labelFormat` `default`, only tabs whose names repeat
/// get a description, as short as tells them apart.
pub fn tab_labels(inputs: &[LabelInput], format: LabelFormat) -> Vec<TabLabel> {
    let pick = |input: &LabelInput| match format {
        LabelFormat::Short => input.short.clone(),
        LabelFormat::Long => input.long.clone(),
        LabelFormat::Default | LabelFormat::Medium => input.medium.clone(),
    };
    let mut labels: Vec<(TabLabel, bool)> = inputs
        .iter()
        .map(|input| {
            let description = pick(input);
            let valid = description.is_some();
            let label = TabLabel {
                name: input.name.clone(),
                description: description.unwrap_or_default(),
            };
            (label, valid)
        })
        .collect();
    if format == LabelFormat::Default {
        shorten_labels(inputs, &mut labels);
    }
    labels.into_iter().map(|(label, _)| label).collect()
}

/// `shortenTabLabels`
fn shorten_labels(inputs: &[LabelInput], labels: &mut [(TabLabel, bool)]) {
    // The tabs of each name, in order.
    let mut by_name: Vec<(String, Vec<usize>)> = Vec::new();
    for (index, (label, valid)) in labels.iter().enumerate() {
        if !valid {
            continue;
        }
        match by_name.iter_mut().find(|(name, _)| *name == label.name) {
            Some((_, indexes)) => indexes.push(index),
            None => by_name.push((label.name.clone(), vec![index])),
        }
    }
    for (_, same_name) in by_name {
        if same_name.len() == 1 {
            labels[same_name[0]].0.description.clear();
            continue;
        }
        let group = |labels: &[(TabLabel, bool)]| {
            let mut by_description: Vec<(String, Vec<usize>)> = Vec::new();
            for &index in &same_name {
                let description = &labels[index].0.description;
                match by_description
                    .iter_mut()
                    .find(|(known, _)| known == description)
                {
                    Some((_, indexes)) => indexes.push(index),
                    None => by_description.push((description.clone(), vec![index])),
                }
            }
            by_description
        };
        let mut by_description = group(labels);
        // Tabs with the same description: do the full folders differ?
        let use_long = by_description.iter().any(|(_, indexes)| {
            indexes.len() > 1 && {
                let long = |index: &usize| inputs[*index].long.clone();
                let first = long(&indexes[0]);
                indexes[1..].iter().any(|index| long(index) != first)
            }
        });
        if use_long {
            for &index in &same_name {
                labels[index].0.description = inputs[index].long.clone().unwrap_or_default();
            }
            by_description = group(labels);
        }
        if by_description.len() == 1 {
            for &index in &same_name {
                labels[index].0.description.clear();
            }
            continue;
        }
        let descriptions: Vec<Option<String>> = by_description
            .iter()
            .map(|(description, _)| Some(description.clone()))
            .collect();
        let shortened = shorten(&descriptions, std::path::MAIN_SEPARATOR);
        let shortened: HashMap<&str, String> = by_description
            .iter()
            .zip(shortened)
            .map(|((description, _), short)| (description.as_str(), short.unwrap_or_default()))
            .collect();
        for &index in &same_name {
            let description = labels[index].0.description.clone();
            if let Some(short) = shortened.get(description.as_str()) {
                labels[index].0.description.clone_from(short);
            }
        }
    }
}

/// The most characters of the first line that name an untitled file.
const FIRST_LINE_NAME_MAX_LENGTH: usize = 40;
/// The characters of the first line that are looked at.
const FIRST_LINE_NAME_CANDIDATE_MAX_LENGTH: usize = FIRST_LINE_NAME_MAX_LENGTH * 10;

/// The name `workbench.editor.untitled.labelFormat` `content` gives an untitled file: the first
/// words of its first line, with the spaces between them made one. `None` when the line has no
/// word.
pub fn first_line_name(text: &str) -> Option<String> {
    let line = text.split(['\n', '\r']).next().unwrap_or_default();
    let candidate: String = line
        .chars()
        .take(FIRST_LINE_NAME_CANDIDATE_MAX_LENGTH)
        .collect();
    let normalized = candidate
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .replace('\u{202e}', "");
    let name: String = normalized
        .chars()
        .take(FIRST_LINE_NAME_MAX_LENGTH)
        .collect();
    // VS Code's word definition: a run of letters or digits.
    name.chars().any(char::is_alphanumeric).then_some(name)
}

#[cfg(test)]
mod tests {
    use settings::LabelFormat;

    use super::*;

    fn shortened(paths: &[&str]) -> Vec<String> {
        let paths: Vec<Option<String>> = paths.iter().map(|path| Some((*path).into())).collect();
        shorten(&paths, '\\')
            .into_iter()
            .map(Option::unwrap_or_default)
            .collect()
    }

    #[test]
    fn shorten_windows() {
        // nothing to shorten
        assert_eq!(shortened(&["a"]), ["a"]);
        assert_eq!(shortened(&["a", "b"]), ["a", "b"]);
        assert_eq!(shortened(&["a", "b", "c"]), ["a", "b", "c"]);
        assert_eq!(
            shortened(&["\\\\x\\a", "\\\\x\\a"]),
            ["\\\\x\\a", "\\\\x\\a"]
        );
        assert_eq!(shortened(&["C:\\a", "C:\\b"]), ["C:\\a", "C:\\b"]);

        // completely different paths
        assert_eq!(
            shortened(&["a\\b", "c\\d", "e\\f"]),
            ["…\\b", "…\\d", "…\\f"]
        );

        // same beginning
        assert_eq!(shortened(&["a", "a\\b"]), ["a", "…\\b"]);
        assert_eq!(shortened(&["a\\b", "a\\b\\c"]), ["…\\b", "…\\c"]);
        assert_eq!(shortened(&["a", "a\\b", "a\\b\\c"]), ["a", "…\\b", "…\\c"]);
        assert_eq!(
            shortened(&["x:\\a\\b", "x:\\a\\c"]),
            ["x:\\…\\b", "x:\\…\\c"]
        );
        assert_eq!(
            shortened(&["\\\\a\\b", "\\\\a\\c"]),
            ["\\\\a\\b", "\\\\a\\c"]
        );

        // same ending
        assert_eq!(shortened(&["a", "b\\a"]), ["a", "b\\…"]);
        assert_eq!(shortened(&["a\\b\\c", "d\\b\\c"]), ["a\\…", "d\\…"]);
        assert_eq!(shortened(&["a\\b\\c\\d", "f\\b\\c\\d"]), ["a\\…", "f\\…"]);
        assert_eq!(
            shortened(&["d\\e\\a\\b\\c", "d\\b\\c"]),
            ["…\\a\\…", "d\\b\\…"]
        );
        assert_eq!(
            shortened(&["a\\b\\c\\d", "a\\f\\b\\c\\d"]),
            ["a\\b\\…", "…\\f\\…"]
        );
        assert_eq!(shortened(&["a\\b\\a", "b\\b\\a"]), ["a\\b\\…", "b\\b\\…"]);
        assert_eq!(
            shortened(&["d\\f\\a\\b\\c", "h\\d\\b\\c"]),
            ["…\\a\\…", "h\\…"]
        );
        assert_eq!(
            shortened(&["a\\b\\c", "x:\\0\\a\\b\\c"]),
            ["a\\b\\c", "x:\\0\\…"]
        );
        assert_eq!(
            shortened(&["x:\\a\\b\\c", "x:\\0\\a\\b\\c"]),
            ["x:\\a\\…", "x:\\0\\…"]
        );
        assert_eq!(shortened(&["x:\\a\\b", "y:\\a\\b"]), ["x:\\…", "y:\\…"]);
        assert_eq!(shortened(&["x:\\a", "x:\\c"]), ["x:\\a", "x:\\c"]);
        assert_eq!(shortened(&["x:\\a\\b", "y:\\x\\a\\b"]), ["x:\\…", "y:\\…"]);
        assert_eq!(
            shortened(&["\\\\x\\b", "\\\\y\\b"]),
            ["\\\\x\\…", "\\\\y\\…"]
        );
        assert_eq!(
            shortened(&["\\\\x\\a", "\\\\x\\b"]),
            ["\\\\x\\a", "\\\\x\\b"]
        );

        // same name ending
        assert_eq!(
            shortened(&["a\\b", "a\\c", "a\\e-b"]),
            ["…\\b", "…\\c", "…\\e-b"]
        );

        // same in the middle
        assert_eq!(shortened(&["a\\b\\c", "d\\b\\e"]), ["…\\c", "…\\e"]);

        // case-sensitive
        assert_eq!(shortened(&["a\\b\\c", "d\\b\\C"]), ["…\\c", "…\\C"]);

        // empty or null
        assert_eq!(
            shorten(&[Some(String::new()), None], '\\'),
            [Some(".\\".to_owned()), None]
        );

        assert_eq!(
            shortened(&["a", "a\\b", "a\\b\\c", "d\\b\\c", "d\\b"]),
            ["a", "a\\b", "a\\b\\c", "d\\b\\c", "d\\b"]
        );
        assert_eq!(shortened(&["a", "a\\b", "b"]), ["a", "a\\b", "b"]);
        assert_eq!(
            shortened(&["", "a", "b", "b\\c", "a\\c"]),
            [".\\", "a", "b", "b\\c", "a\\c"]
        );
    }

    /// A file in the project at `C:\p`: its name and its three descriptions.
    fn file(path: &str) -> LabelInput {
        let (dir, name) = path.rsplit_once('\\').unwrap_or(("", path));
        LabelInput {
            name: name.into(),
            short: Some(dir.rsplit('\\').next().unwrap_or("p").into()),
            medium: Some(dir.into()),
            long: Some(if dir.is_empty() {
                "C:\\p".into()
            } else {
                format!("C:\\p\\{dir}")
            }),
        }
    }

    fn untitled(name: &str) -> LabelInput {
        LabelInput {
            name: name.into(),
            short: None,
            medium: None,
            long: None,
        }
    }

    fn read(labels: Vec<TabLabel>) -> Vec<(String, String)> {
        labels
            .into_iter()
            .map(|label| (label.name, label.description))
            .collect()
    }

    fn pairs(expected: &[(&str, &str)]) -> Vec<(String, String)> {
        expected
            .iter()
            .map(|(name, description)| ((*name).into(), (*description).into()))
            .collect()
    }

    #[test]
    fn a_name_no_other_tab_has_has_no_description() {
        let inputs = [file("src\\a.rs"), file("src\\b.rs"), untitled("Untitled-1")];
        assert_eq!(
            read(tab_labels(&inputs, LabelFormat::Default)),
            pairs(&[("a.rs", ""), ("b.rs", ""), ("Untitled-1", "")])
        );
    }

    #[test]
    fn the_same_name_shows_the_shortest_part_of_the_folder_that_differs() {
        let inputs = [
            file("src\\x\\mod.rs"),
            file("src\\y\\mod.rs"),
            file("lib.rs"),
        ];
        assert_eq!(
            read(tab_labels(&inputs, LabelFormat::Default)),
            pairs(&[("mod.rs", "…\\x"), ("mod.rs", "…\\y"), ("lib.rs", "")])
        );
    }

    #[test]
    fn the_same_relative_folder_in_two_places_shows_the_full_folders() {
        // The same name in the same folder relative to two roots: only the long descriptions
        // differ.
        let mut outside = file("src\\a.rs");
        outside.long = Some("D:\\q\\src".into());
        let inputs = [file("src\\a.rs"), outside];
        assert_eq!(
            read(tab_labels(&inputs, LabelFormat::Default)),
            pairs(&[("a.rs", "C:\\p\\…"), ("a.rs", "D:\\q\\…")])
        );
    }

    #[test]
    fn the_same_file_twice_shows_no_description() {
        let inputs = [file("src\\a.rs"), file("src\\a.rs")];
        assert_eq!(
            read(tab_labels(&inputs, LabelFormat::Default)),
            pairs(&[("a.rs", ""), ("a.rs", "")])
        );
    }

    #[test]
    fn short_medium_and_long_always_show_their_description() {
        let inputs = [file("src\\x\\a.rs"), untitled("Untitled-1")];
        assert_eq!(
            read(tab_labels(&inputs, LabelFormat::Short)),
            pairs(&[("a.rs", "x"), ("Untitled-1", "")])
        );
        assert_eq!(
            read(tab_labels(&inputs, LabelFormat::Medium)),
            pairs(&[("a.rs", "src\\x"), ("Untitled-1", "")])
        );
        assert_eq!(
            read(tab_labels(&inputs, LabelFormat::Long)),
            pairs(&[("a.rs", "C:\\p\\src\\x"), ("Untitled-1", "")])
        );
    }

    #[test]
    fn an_untitled_file_is_named_after_the_words_of_its_first_line() {
        assert_eq!(first_line_name(""), None);
        assert_eq!(first_line_name("   \n hello"), None);
        assert_eq!(first_line_name("-- !! --"), None);
        assert_eq!(
            first_line_name("  hello \t  world  \nmore").as_deref(),
            Some("hello world")
        );
        let long = "word ".repeat(20);
        assert_eq!(first_line_name(&long).unwrap().chars().count(), 40);
        // The right-to-left override goes.
        assert_eq!(first_line_name("ab\u{202e}c").as_deref(), Some("abc"));
        // Only the first 400 characters of the line count.
        let late = format!("{}x", " ".repeat(400));
        assert_eq!(first_line_name(&late), None);
    }
}
