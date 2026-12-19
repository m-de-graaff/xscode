//! File nesting: which files of a folder show under another (`explorer.fileNesting.*`). A port of
//! VS Code 1.150.0's `src/vs/workbench/contrib/files/common/explorerFileNestingTrie.ts` (MIT,
//! Copyright (c) Microsoft Corporation): parent patterns with at most one `*`, whose value can be
//! used in the children's patterns as `${capture}`, with `${basename}`, `${extname}` and
//! `${dirname}` of the parent.

use std::collections::{BTreeSet, HashMap, HashSet};

/// The parts of a parent's name that its children's patterns can use.
struct Attributes<'a> {
    basename: &'a str,
    extname: &'a str,
    dirname: &'a str,
}

fn attributes<'a>(name: &'a str, dirname: &'a str) -> Attributes<'a> {
    match name.rfind('.') {
        Some(dot) if dot >= 1 => Attributes {
            basename: &name[..dot],
            extname: &name[dot + 1..],
            dirname,
        },
        _ => Attributes {
            basename: name,
            extname: "",
            dirname,
        },
    }
}

/// `ExplorerFileNestingTrie`.
pub struct Nester {
    root: PreTrie,
    /// Names compare in lower case, as on Windows' file systems.
    ignore_case: bool,
}

impl Nester {
    /// From `explorer.fileNesting.patterns`: each parent pattern and its children's patterns,
    /// comma separated.
    pub fn new(patterns: &[(String, String)], ignore_case: bool) -> Self {
        let aware = |text: &str| {
            if ignore_case {
                text.to_lowercase()
            } else {
                text.to_owned()
            }
        };
        let mut root = PreTrie::default();
        for (parent, children) in patterns {
            let parent = aware(parent.trim());
            if parent.is_empty() {
                continue;
            }
            for child in children.split(',') {
                let child = aware(child.replace('\u{200b}', "").trim());
                if !child.is_empty() {
                    root.add(&parent, &child);
                }
            }
        }
        Self { root, ignore_case }
    }

    /// `nest`: each file of `files` that is not nested under another, with the files nested under
    /// it, in the case they have in `files`. `dirname` is the folder's name.
    pub fn nest(&self, files: &[String], dirname: &str) -> HashMap<String, BTreeSet<String>> {
        let key = |name: &str| {
            if self.ignore_case {
                name.to_lowercase()
            } else {
                name.to_owned()
            }
        };
        let dirname = key(dirname);
        let names: HashMap<String, &String> = files.iter().map(|file| (key(file), file)).collect();
        let mut parent_finder = PreTrie::default();
        for parent in names.keys() {
            let attributes = attributes(parent, &dirname);
            for child in self.root.get(parent, &attributes) {
                parent_finder.add(&child, parent);
            }
        }
        let mut result: HashMap<String, BTreeSet<String>> = HashMap::new();
        for file in names.keys() {
            let mut ancestors = root_ancestors(&parent_finder, file, &dirname, &mut HashSet::new());
            if ancestors.is_empty() {
                ancestors.push(file.clone());
            }
            for ancestor in ancestors {
                let nested = result.entry(names[&ancestor].clone()).or_default();
                if *file != ancestor {
                    nested.insert(names[file].clone());
                }
            }
        }
        result
    }
}

/// `findAllRootAncestors`: the files a file is nested under that are not nested themselves.
fn root_ancestors(
    finder: &PreTrie,
    file: &str,
    dirname: &str,
    seen: &mut HashSet<String>,
) -> Vec<String> {
    if !seen.insert(file.to_owned()) {
        return Vec::new();
    }
    let attributes = attributes(file, dirname);
    let mut ancestors: Vec<String> = finder.get(file, &attributes);
    ancestors.sort();
    ancestors.dedup();
    ancestors.retain(|ancestor| ancestor != file);
    if ancestors.is_empty() {
        return vec![file.to_owned()];
    }
    ancestors
        .iter()
        .flat_map(|ancestor| root_ancestors(finder, ancestor, dirname, seen))
        .collect()
}

/// Keys by their first characters, up to a `*`.
#[derive(Default)]
struct PreTrie {
    value: SufTrie,
    map: HashMap<char, PreTrie>,
}

impl PreTrie {
    fn add(&mut self, key: &str, value: &str) {
        match key.chars().next() {
            None | Some('*') => self.value.add(key, value),
            Some(head) => self
                .map
                .entry(head)
                .or_default()
                .add(&key[head.len_utf8()..], value),
        }
    }

    fn get(&self, key: &str, attributes: &Attributes) -> Vec<String> {
        let mut results = self.value.get(key, attributes);
        if let Some(head) = key.chars().next()
            && let Some(existing) = self.map.get(&head)
        {
            results.extend(existing.get(&key[head.len_utf8()..], attributes));
        }
        results
    }
}

/// The rest of a key, by its last characters, up to the `*`.
#[derive(Default)]
struct SufTrie {
    star: Vec<Substitution>,
    epsilon: Vec<Substitution>,
    map: HashMap<char, SufTrie>,
}

impl SufTrie {
    fn add(&mut self, key: &str, value: &str) {
        if key == "*" {
            self.star.push(Substitution::new(value));
        } else if key.is_empty() {
            self.epsilon.push(Substitution::new(value));
        } else {
            let tail = key.chars().next_back().unwrap_or_default();
            // VS Code throws on a second `*`; such a pattern nests nothing.
            if tail == '*' {
                return;
            }
            self.map
                .entry(tail)
                .or_default()
                .add(&key[..key.len() - tail.len_utf8()], value);
        }
    }

    fn get(&self, key: &str, attributes: &Attributes) -> Vec<String> {
        let mut results = Vec::new();
        if key.is_empty() {
            results.extend(self.epsilon.iter().map(|s| s.substitute(attributes, "")));
        }
        results.extend(self.star.iter().map(|s| s.substitute(attributes, key)));
        if let Some(tail) = key.chars().next_back()
            && let Some(existing) = self.map.get(&tail)
        {
            results.extend(existing.get(&key[..key.len() - tail.len_utf8()], attributes));
        }
        results
    }
}

enum Token {
    Text(String),
    Capture,
    Basename,
    Extname,
    Dirname,
}

/// A child's pattern with its `${...}` or `$(...)` tokens.
struct Substitution(Vec<Token>);

impl Substitution {
    fn new(pattern: &str) -> Self {
        let mut tokens = Vec::new();
        let mut rest = pattern;
        while let Some(at) = rest.find('$') {
            let after = &rest[at + 1..];
            let token = ["capture", "basename", "dirname", "extname"]
                .iter()
                .find_map(|name| {
                    let open = after.chars().next()?;
                    let close = match open {
                        '{' => '}',
                        '(' => ')',
                        _ => return None,
                    };
                    let inner = after[1..].strip_prefix(name)?;
                    inner.starts_with(close).then_some((*name, name.len() + 2))
                });
            match token {
                Some((name, length)) => {
                    tokens.push(Token::Text(rest[..at].to_owned()));
                    tokens.push(match name {
                        "capture" => Token::Capture,
                        "basename" => Token::Basename,
                        "dirname" => Token::Dirname,
                        _ => Token::Extname,
                    });
                    rest = &after[length..];
                }
                None => {
                    tokens.push(Token::Text(rest[..=at].to_owned()));
                    rest = after;
                }
            }
        }
        tokens.push(Token::Text(rest.to_owned()));
        Self(tokens)
    }

    fn substitute(&self, attributes: &Attributes, capture: &str) -> String {
        self.0
            .iter()
            .map(|token| match token {
                Token::Text(text) => text.as_str(),
                Token::Capture => capture,
                Token::Basename => attributes.basename,
                Token::Extname => attributes.extname,
                Token::Dirname => attributes.dirname,
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// From VS Code's `explorerFileNestingTrie.test.ts`.
    fn nest(patterns: &[(&str, &str)], files: &[&str]) -> Vec<(String, Vec<String>)> {
        let patterns: Vec<_> = patterns
            .iter()
            .map(|(a, b)| ((*a).to_owned(), (*b).to_owned()))
            .collect();
        let files: Vec<_> = files.iter().map(|f| (*f).to_owned()).collect();
        let mut nested: Vec<_> = Nester::new(&patterns, false)
            .nest(&files, "dir")
            .into_iter()
            .map(|(parent, children)| (parent, children.into_iter().collect()))
            .collect();
        nested.sort();
        nested
    }

    fn expect(pairs: &[(&str, &[&str])]) -> Vec<(String, Vec<String>)> {
        pairs
            .iter()
            .map(|(parent, children)| {
                let children = children.iter().map(|c| (*c).to_owned()).collect();
                ((*parent).to_owned(), children)
            })
            .collect()
    }

    #[test]
    fn nests_basic_example() {
        let patterns = [
            ("*.ts", "${capture}.*.ts, ${capture}.js"),
            ("*.js", "${capture}.min.js"),
        ];
        let files = ["a.ts", "a.d.ts", "a.js", "a.min.js", "b.ts", "b.min.js"];
        assert_eq!(
            nest(&patterns, &files),
            expect(&[
                ("a.ts", &["a.d.ts", "a.js", "a.min.js"]),
                ("b.min.js", &[]),
                ("b.ts", &[]),
            ])
        );
    }

    #[test]
    fn nests_with_basename_extname_and_dirname() {
        let patterns = [
            ("*.ts", "$(basename).$(extname).map"),
            ("index.*", "$(dirname).md"),
        ];
        let files = ["a.ts", "a.ts.map", "index.html", "dir.md", "other.md"];
        assert_eq!(
            nest(&patterns, &files),
            expect(&[
                ("a.ts", &["a.ts.map"]),
                ("index.html", &["dir.md"]),
                ("other.md", &[]),
            ])
        );
    }

    #[test]
    fn a_file_nested_twice_goes_under_both_roots() {
        let patterns = [("a", "c"), ("b", "c")];
        assert_eq!(
            nest(&patterns, &["a", "b", "c"]),
            expect(&[("a", &["c"]), ("b", &["c"])])
        );
    }

    #[test]
    fn nesting_goes_to_the_root_and_cycles_end() {
        let patterns = [("a", "b"), ("b", "c"), ("c", "a")];
        // Every file is nested under another: each is its own root then, as in VS Code.
        let nested = nest(&patterns, &["a", "b", "c"]);
        assert_eq!(nested.len(), 3, "{nested:?}");
        let patterns = [("*.ts", "${capture}.js"), ("*.js", "${capture}.js.map")];
        assert_eq!(
            nest(&patterns, &["a.ts", "a.js", "a.js.map"]),
            expect(&[("a.ts", &["a.js", "a.js.map"])])
        );
    }

    #[test]
    fn names_compare_in_lower_case_on_windows() {
        let patterns = [("*.ts".to_owned(), "${capture}.js".to_owned())];
        let files = ["A.ts".to_owned(), "a.JS".to_owned()];
        let nested = Nester::new(&patterns, true).nest(&files, "dir");
        assert_eq!(nested["A.ts"].iter().collect::<Vec<_>>(), ["a.JS"]);
    }
}
