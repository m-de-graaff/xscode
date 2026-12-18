//! The colors of VS Code's colorize test files, against the colors VS Code 1.150.0 gives them.
//! The files in `colorize/` are from `extensions/vscode-colorize-tests/test` (MIT, Copyright (c)
//! Microsoft Corporation): each `.json` lists the tokens of a file with their colors in Dark 2026,
//! Dark+ and Light+.

use std::path::Path;

use buffer::{Eol, TextBuffer};
use syntax::{Language, Syntax};
use theme::{Color, ColorTheme, built_in_themes, find};

const FILES: &[&str] = &[
    "test.rs",
    "test-6611.rs",
    "test-166781.rs",
    "test.ts",
    "test-keywords.ts",
    "test-strings.ts",
    "test-brackets.tsx",
    "test.js",
    "test.jsx",
    "test.json",
];

/// The themes of the expected colors, in their order in the `.json` files.
const THEMES: &[&str] = &["Dark 2026", "Dark+", "Light+"];

fn theme(name: &str) -> ColorTheme {
    find(&built_in_themes(), name).unwrap().load().unwrap()
}

fn hex(color: Color) -> String {
    if color.alpha() == 0xff {
        format!("#{:06X}", color.0 >> 8)
    } else {
        format!("#{:08X}", color.0)
    }
}

/// Our color of each char of each line.
fn our_colors(path: &str, text: &str, theme: &ColorTheme) -> Vec<Vec<String>> {
    let language = Language::for_path(Path::new(path)).unwrap();
    let buffer = TextBuffer::exact(text, Eol::Lf);
    let mut syntax = Syntax::new(language);
    let job = syntax.parse_job(&buffer).unwrap();
    syntax.parsed(job.run());
    let lines = buffer.line_count();
    syntax
        .highlights(&buffer, 1..lines + 1)
        .iter()
        .enumerate()
        .map(|(index, spans)| {
            let len = buffer.line_len(index + 1);
            let mut colors = vec![hex(theme.tokens.defaults().foreground); len];
            for span in spans {
                let scopes = language.scopes(span.scope);
                let path: Vec<&str> = scopes.iter().map(String::as_str).collect();
                let style = theme.tokens.style(&path);
                for color in &mut colors[span.chars.clone()] {
                    *color = hex(style.foreground);
                }
            }
            colors
        })
        .collect()
}

/// VS Code's color of each char that is not white space, with ours: (line, char, text, theirs,
/// ours).
fn compare(file: &str, theme_index: usize) -> Vec<(usize, usize, char, String, String)> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/colorize");
    let text = std::fs::read_to_string(folder.join(file)).unwrap();
    let expected: Vec<Vec<String>> = serde_json::from_str(
        &std::fs::read_to_string(folder.join(format!("{file}.json"))).unwrap(),
    )
    .unwrap();
    let theme = theme(THEMES[theme_index]);
    let ours = our_colors(file, &text, &theme);
    let lines: Vec<Vec<char>> = text.lines().map(|line| line.chars().collect()).collect();
    let (mut line, mut column) = (0, 0);
    let mut result = Vec::new();
    for token in &expected {
        for c in token[0].chars() {
            while column >= lines[line].len() {
                line += 1;
                column = 0;
            }
            assert_eq!(lines[line][column], c, "{file} {line} {column}");
            if !c.is_whitespace() {
                let theirs = token[1 + theme_index].clone();
                result.push((line + 1, column, c, theirs, ours[line][column].clone()));
            }
            column += 1;
        }
    }
    result
}

/// The share of chars with VS Code's color, per language and theme.
fn agreement(extension: &str, theme_index: usize) -> f64 {
    let (mut same, mut all) = (0, 0);
    for file in FILES.iter().filter(|file| file.ends_with(extension)) {
        for (_, _, _, theirs, ours) in compare(file, theme_index) {
            all += 1;
            same += usize::from(theirs == ours);
        }
    }
    same as f64 / all as f64
}

/// The least share of chars with VS Code's colors, per language: what is left are VS Code's
/// grammars' own quirks, such as `fn foo<A,B> -> C` without parameters.
const MINIMUMS: &[(&str, f64)] = &[
    (".rs", 0.91),
    (".ts", 0.97),
    (".tsx", 0.99),
    (".js", 0.98),
    (".jsx", 0.94),
    (".json", 0.97),
];

#[test]
fn colors_are_mostly_vs_codes() {
    for (index, theme) in THEMES.iter().enumerate() {
        for &(extension, minimum) in MINIMUMS {
            let agreement = agreement(extension, index);
            eprintln!("{theme:10} {extension:6} {:.1} %", agreement * 100.0);
            assert!(agreement >= minimum, "{theme} {extension}: {agreement}");
        }
    }
}

/// `COLORIZE_FILE=test.rs cargo test -p theme --test colorize differences -- --ignored` lists
/// each char whose color differs, in the theme `COLORIZE_THEME` (0 for Dark 2026).
#[test]
#[ignore = "a tool, not a test"]
fn differences() {
    let file = std::env::var("COLORIZE_FILE").expect("COLORIZE_FILE");
    let theme_index = std::env::var("COLORIZE_THEME").map_or(0, |t| t.parse().unwrap());
    for (line, column, c, theirs, ours) in compare(&file, theme_index) {
        if theirs != ours {
            eprintln!("{line}:{column} {c:?} vs code {theirs} ours {ours}");
        }
    }
}
