//! The colors of TextMate scopes. A port of vscode-textmate's `src/theme.ts` (MIT, Copyright (c)
//! Microsoft Corporation), at the version VS Code 1.150.0 uses: rules are sorted, folded into a
//! trie by the parts of their scope, and the most specific rule for a scope path wins.

use std::cmp::Ordering;
use std::collections::HashMap;

use serde_json::Value;

use crate::Color;

/// Italic, bold, underline and strikethrough, as bits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub struct FontStyle(pub u8);

impl FontStyle {
    pub const ITALIC: u8 = 1;
    pub const BOLD: u8 = 2;
    pub const UNDERLINE: u8 = 4;
    pub const STRIKETHROUGH: u8 = 8;

    pub fn italic(self) -> bool {
        self.0 & Self::ITALIC != 0
    }
    pub fn bold(self) -> bool {
        self.0 & Self::BOLD != 0
    }
    pub fn underline(self) -> bool {
        self.0 & Self::UNDERLINE != 0
    }
    pub fn strikethrough(self) -> bool {
        self.0 & Self::STRIKETHROUGH != 0
    }

    /// `"italic bold"` and the like. Other words are left out.
    fn parse(text: &str) -> FontStyle {
        let mut style = 0;
        for word in text.split(' ') {
            style |= match word {
                "italic" => Self::ITALIC,
                "bold" => Self::BOLD,
                "underline" => Self::UNDERLINE,
                "strikethrough" => Self::STRIKETHROUGH,
                _ => 0,
            };
        }
        FontStyle(style)
    }
}

/// What a rule sets. `None` is not set: an outer scope's value stays.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Match {
    pub font_style: Option<FontStyle>,
    pub foreground: Option<Color>,
    pub background: Option<Color>,
}

/// How a token looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Style {
    pub foreground: Color,
    pub background: Color,
    pub font_style: FontStyle,
}

#[derive(Debug, Clone)]
struct ParsedRule {
    scope: String,
    /// The deepest first.
    parent_scopes: Option<Vec<String>>,
    index: usize,
    font_style: Option<FontStyle>,
    foreground: Option<Color>,
    background: Option<Color>,
}

#[derive(Debug, Clone)]
struct Rule {
    scope_depth: usize,
    /// The deepest first.
    parent_scopes: Vec<String>,
    font_style: Option<FontStyle>,
    foreground: Option<Color>,
    background: Option<Color>,
}

impl Rule {
    fn accept_overwrite(&mut self, depth: usize, other: &Match) {
        self.scope_depth = self.scope_depth.max(depth);
        if other.font_style.is_some() {
            self.font_style = other.font_style;
        }
        if other.foreground.is_some() {
            self.foreground = other.foreground;
        }
        if other.background.is_some() {
            self.background = other.background;
        }
    }

    fn as_match(&self) -> Match {
        Match {
            font_style: self.font_style,
            foreground: self.foreground,
            background: self.background,
        }
    }
}

#[derive(Debug, Clone)]
struct TrieElement {
    main: Rule,
    with_parents: Vec<Rule>,
    children: HashMap<String, TrieElement>,
}

impl TrieElement {
    fn new(main: Rule, with_parents: Vec<Rule>) -> Self {
        Self {
            main,
            with_parents,
            children: HashMap::new(),
        }
    }

    /// The rules for a scope, the most specific first.
    fn matches(&self, scope: &str) -> Vec<&Rule> {
        if !scope.is_empty() {
            let (head, tail) = scope.split_once('.').unwrap_or((scope, ""));
            if let Some(child) = self.children.get(head) {
                return child.matches(tail);
            }
        }
        let mut rules: Vec<&Rule> = self.with_parents.iter().collect();
        rules.push(&self.main);
        rules.sort_by(|a, b| by_specificity(a, b));
        rules
    }

    fn insert(&mut self, depth: usize, scope: &str, parents: Option<&[String]>, set: &Match) {
        if scope.is_empty() {
            self.insert_here(depth, parents, set);
            return;
        }
        let (head, tail) = scope.split_once('.').unwrap_or((scope, ""));
        let child = self
            .children
            .entry(head.to_owned())
            .or_insert_with(|| TrieElement::new(self.main.clone(), self.with_parents.clone()));
        child.insert(depth + 1, tail, parents, set);
    }

    fn insert_here(&mut self, depth: usize, parents: Option<&[String]>, set: &Match) {
        let Some(parents) = parents else {
            self.main.accept_overwrite(depth, set);
            return;
        };
        if let Some(rule) = self
            .with_parents
            .iter_mut()
            .find(|rule| rule.parent_scopes == parents)
        {
            rule.accept_overwrite(depth, set);
            return;
        }
        // A new rule starts from the main one.
        self.with_parents.push(Rule {
            scope_depth: depth,
            parent_scopes: parents.to_vec(),
            font_style: set.font_style.or(self.main.font_style),
            foreground: set.foreground.or(self.main.foreground),
            background: set.background.or(self.main.background),
        });
    }
}

/// `_cmpBySpecificity`: deeper scopes first, then longer parent scopes, then more of them.
fn by_specificity(a: &Rule, b: &Rule) -> Ordering {
    if a.scope_depth != b.scope_depth {
        return b.scope_depth.cmp(&a.scope_depth);
    }
    let (mut ai, mut bi) = (0, 0);
    loop {
        // Child combinators do not count.
        if a.parent_scopes.get(ai).is_some_and(|scope| scope == ">") {
            ai += 1;
        }
        if b.parent_scopes.get(bi).is_some_and(|scope| scope == ">") {
            bi += 1;
        }
        let (Some(a_scope), Some(b_scope)) = (a.parent_scopes.get(ai), b.parent_scopes.get(bi))
        else {
            break;
        };
        // JavaScript compares lengths in UTF-16 units.
        let a_len = a_scope.encode_utf16().count();
        let b_len = b_scope.encode_utf16().count();
        if a_len != b_len {
            return b_len.cmp(&a_len);
        }
        ai += 1;
        bi += 1;
    }
    b.parent_scopes.len().cmp(&a.parent_scopes.len())
}

/// `strArrCmp`: none first, then shorter, then by each scope.
fn cmp_parents(a: &Option<Vec<String>>, b: &Option<Vec<String>>) -> Ordering {
    match (a, b) {
        (None, None) => Ordering::Equal,
        (None, Some(_)) => Ordering::Less,
        (Some(_), None) => Ordering::Greater,
        (Some(a), Some(b)) if a.len() == b.len() => a.cmp(b),
        (Some(a), Some(b)) => a.len().cmp(&b.len()),
    }
}

/// `_matchesScope`: the same scope, or one under it.
fn matches_scope(scope: &str, pattern: &str) -> bool {
    scope == pattern
        || scope
            .strip_prefix(pattern)
            .is_some_and(|rest| rest.starts_with('.'))
}

/// `_scopePathMatchesParentScopes`. `path` is the outer scopes, the deepest last.
fn path_matches_parents(path: &[&str], parents: &[String]) -> bool {
    let mut path = path;
    let mut index = 0;
    while index < parents.len() {
        let mut pattern = parents[index].as_str();
        let mut must_match = false;
        if pattern == ">" {
            if index == parents.len() - 1 {
                return false;
            }
            index += 1;
            pattern = parents[index].as_str();
            must_match = true;
        }
        loop {
            let Some((last, rest)) = path.split_last() else {
                return false;
            };
            if matches_scope(last, pattern) {
                path = rest;
                break;
            }
            if must_match {
                return false;
            }
            path = rest;
        }
        index += 1;
    }
    true
}

/// The token colors of a theme.
#[derive(Debug, Clone)]
pub struct TokenTheme {
    defaults: Style,
    root: TrieElement,
}

impl TokenTheme {
    /// `parseTheme` and `resolveParsedThemeRules`, from the rules of a theme's `tokenColors`.
    /// A theme of foreground colors only: the default text and background, then a color for
    /// each group of scopes.
    pub fn from_colors(
        foreground: Color,
        background: Color,
        rules: &[(&[&str], Color)],
    ) -> TokenTheme {
        let hex = |color: Color| format!("#{:08x}", color.0);
        let mut values = vec![serde_json::json!({
            "settings": { "foreground": hex(foreground), "background": hex(background) }
        })];
        values.extend(rules.iter().map(|(scopes, color)| {
            serde_json::json!({ "scope": scopes, "settings": { "foreground": hex(*color) } })
        }));
        TokenTheme::new(&values)
    }

    pub fn new(rules: &[Value]) -> TokenTheme {
        let mut parsed = parse_rules(rules);
        parsed.sort_by(|a, b| {
            a.scope
                .encode_utf16()
                .cmp(b.scope.encode_utf16())
                .then_with(|| cmp_parents(&a.parent_scopes, &b.parent_scopes))
                .then(a.index.cmp(&b.index))
        });
        let mut defaults = Style {
            foreground: Color(0x000000ff),
            background: Color(0xffffffff),
            font_style: FontStyle(0),
        };
        let mut rest = parsed.as_slice();
        while let Some((first, others)) = rest.split_first() {
            if !first.scope.is_empty() {
                break;
            }
            if let Some(style) = first.font_style {
                defaults.font_style = style;
            }
            if let Some(color) = first.foreground {
                defaults.foreground = color;
            }
            if let Some(color) = first.background {
                defaults.background = color;
            }
            rest = others;
        }
        let empty = Rule {
            scope_depth: 0,
            parent_scopes: Vec::new(),
            font_style: None,
            foreground: None,
            background: None,
        };
        let mut root = TrieElement::new(empty, Vec::new());
        for rule in rest {
            let set = Match {
                font_style: rule.font_style,
                foreground: rule.foreground,
                background: rule.background,
            };
            root.insert(0, &rule.scope, rule.parent_scopes.as_deref(), &set);
        }
        TokenTheme { defaults, root }
    }

    /// The colors of text without a scope.
    pub fn defaults(&self) -> Style {
        self.defaults
    }

    /// `Theme.match`: what the rules set for the last scope of a path, the outer scopes first.
    /// `None` when no rule fits.
    pub fn matches(&self, path: &[&str]) -> Option<Match> {
        let Some((scope, parents)) = path.split_last() else {
            return Some(Match {
                font_style: Some(self.defaults.font_style),
                foreground: Some(self.defaults.foreground),
                background: Some(self.defaults.background),
            });
        };
        self.root
            .matches(scope)
            .into_iter()
            .find(|rule| path_matches_parents(parents, &rule.parent_scopes))
            .map(Rule::as_match)
    }

    /// How a token with these scopes looks, the outer first: each scope's match over the outer
    /// ones, as vscode-textmate does when it pushes a scope.
    pub fn style(&self, path: &[&str]) -> Style {
        let mut style = self.defaults;
        for end in 1..=path.len() {
            if let Some(set) = self.matches(&path[..end]) {
                if let Some(font_style) = set.font_style {
                    style.font_style = font_style;
                }
                if let Some(color) = set.foreground {
                    style.foreground = color;
                }
                if let Some(color) = set.background {
                    style.background = color;
                }
            }
        }
        style
    }
}

/// `parseTheme`: one rule per scope selector of each entry.
fn parse_rules(rules: &[Value]) -> Vec<ParsedRule> {
    let mut parsed = Vec::new();
    for (index, entry) in rules.iter().enumerate() {
        let Some(settings) = entry.get("settings").filter(|s| s.is_object()) else {
            continue;
        };
        let scopes: Vec<String> = match entry.get("scope") {
            Some(Value::String(scope)) => scope
                .trim_matches(',')
                .split(',')
                .map(str::to_owned)
                .collect(),
            Some(Value::Array(scopes)) => scopes
                .iter()
                .filter_map(|scope| scope.as_str().map(str::to_owned))
                .collect(),
            _ => vec![String::new()],
        };
        let font_style = settings
            .get("fontStyle")
            .and_then(Value::as_str)
            .map(FontStyle::parse);
        let color = |name: &str| {
            settings
                .get(name)
                .and_then(Value::as_str)
                .filter(|text| valid_hex(text))
                .and_then(Color::parse)
        };
        let foreground = color("foreground");
        let background = color("background");
        for scope in scopes {
            let segments: Vec<&str> = scope.trim().split(' ').collect();
            let (last, parents) = segments.split_last().unwrap_or((&"", &[]));
            let parent_scopes = (!parents.is_empty())
                .then(|| parents.iter().rev().map(|s| (*s).to_owned()).collect());
            parsed.push(ParsedRule {
                scope: (*last).to_owned(),
                parent_scopes,
                index,
                font_style,
                foreground,
                background,
            });
        }
    }
    parsed
}

/// `isValidHexColor`: `#rgb`, `#rgba`, `#rrggbb` or `#rrggbbaa`.
fn valid_hex(text: &str) -> bool {
    text.strip_prefix('#').is_some_and(|hex| {
        matches!(hex.len(), 3 | 4 | 6 | 8) && hex.bytes().all(|b| b.is_ascii_hexdigit())
    })
}
