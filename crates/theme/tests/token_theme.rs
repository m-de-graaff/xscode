//! Ported from vscode-textmate's `src/tests/themes.test.ts` (MIT, Copyright (c) Microsoft
//! Corporation), at the version VS Code 1.150.0 uses: the tests of theme matching.

use serde_json::{Value, json};
use theme::{Color, FontStyle, Match, TokenTheme};

fn theme(rules: Value) -> TokenTheme {
    TokenTheme::new(rules.as_array().unwrap())
}

fn hex(text: &str) -> Option<Color> {
    Color::parse(text)
}

fn foreground(theme: &TokenTheme, path: &[&str]) -> Option<Color> {
    theme.matches(path).and_then(|found| found.foreground)
}

#[test]
fn deeper_matches_win() {
    let theme = theme(json!([
        { "settings": { "foreground": "#100000", "background": "#200000" } },
        { "scope": "punctuation.definition.string.begin.html", "settings": { "foreground": "#300000" } },
        { "scope": "meta.tag punctuation.definition.string", "settings": { "foreground": "#400000" } },
    ]));
    assert_eq!(
        foreground(&theme, &["punctuation.definition.string.begin.html"]),
        hex("#300000")
    );
}

#[test]
fn parent_matches_win_1() {
    let theme = theme(json!([
        { "settings": { "foreground": "#100000", "background": "#200000" } },
        { "scope": "c a", "settings": { "foreground": "#300000" } },
        { "scope": "d a.b", "settings": { "foreground": "#400000" } },
        { "scope": "a", "settings": { "foreground": "#500000" } },
    ]));
    assert_eq!(foreground(&theme, &["d", "a.b"]), hex("#400000"));
}

#[test]
fn parent_matches_win_2() {
    let theme = theme(json!([
        { "settings": { "foreground": "#100000", "background": "#200000" } },
        { "scope": "meta.tag entity", "settings": { "foreground": "#300000" } },
        { "scope": "meta.selector.css entity.name.tag", "settings": { "foreground": "#400000" } },
        { "scope": "entity", "settings": { "foreground": "#500000" } },
    ]));
    let path = [
        "text.html.cshtml",
        "meta.tag.structure.any.html",
        "entity.name.tag.structure.any.html",
    ];
    assert_eq!(foreground(&theme, &path), hex("#300000"));
}

#[test]
fn matching_can_match() {
    let theme = theme(json!([
        { "settings": { "foreground": "#F8F8F2", "background": "#272822" } },
        { "scope": "source, something", "settings": { "background": "#100000" } },
        { "scope": ["bar", "baz"], "settings": { "background": "#200000" } },
        { "scope": "source.css selector bar", "settings": { "fontStyle": "bold" } },
        { "scope": "constant", "settings": { "fontStyle": "italic", "foreground": "#300000" } },
        { "scope": "constant.numeric", "settings": { "foreground": "#400000" } },
        { "scope": "constant.numeric.hex", "settings": { "fontStyle": "bold" } },
        { "scope": "constant.numeric.oct", "settings": { "fontStyle": "bold italic underline" } },
        { "scope": "constant.numeric.dec", "settings": { "fontStyle": "", "foreground": "#500000" } },
        { "scope": "storage.object.bar", "settings": { "fontStyle": "", "foreground": "#600000" } },
    ]));
    let style = |bits: u8| Some(FontStyle(bits));
    let (italic, bold, underline) = (FontStyle::ITALIC, FontStyle::BOLD, FontStyle::UNDERLINE);
    let set = |font_style, foreground: Option<&str>, background: Option<&str>| {
        Some(Match {
            font_style,
            foreground: foreground.and_then(hex),
            background: background.and_then(hex),
        })
    };
    let cases: &[(&[&str], Option<Match>)] = &[
        (&["source"], set(None, None, Some("#100000"))),
        (&["source.ts"], set(None, None, Some("#100000"))),
        (&["source.tss"], set(None, None, Some("#100000"))),
        (&["something"], set(None, None, Some("#100000"))),
        (&["something.ts"], set(None, None, Some("#100000"))),
        (&["something.tss"], set(None, None, Some("#100000"))),
        (&["baz"], set(None, None, Some("#200000"))),
        (&["baz.ts"], set(None, None, Some("#200000"))),
        (&["baz.tss"], set(None, None, Some("#200000"))),
        (&["constant"], set(style(italic), Some("#300000"), None)),
        (
            &["constant.string"],
            set(style(italic), Some("#300000"), None),
        ),
        (&["constant.hex"], set(style(italic), Some("#300000"), None)),
        (
            &["constant.numeric"],
            set(style(italic), Some("#400000"), None),
        ),
        (
            &["constant.numeric.baz"],
            set(style(italic), Some("#400000"), None),
        ),
        (
            &["constant.numeric.hex"],
            set(style(bold), Some("#400000"), None),
        ),
        (
            &["constant.numeric.hex.baz"],
            set(style(bold), Some("#400000"), None),
        ),
        (
            &["constant.numeric.oct"],
            set(style(italic | bold | underline), Some("#400000"), None),
        ),
        (
            &["constant.numeric.oct.baz"],
            set(style(italic | bold | underline), Some("#400000"), None),
        ),
        (
            &["constant.numeric.dec"],
            set(style(0), Some("#500000"), None),
        ),
        (
            &["constant.numeric.dec.baz"],
            set(style(0), Some("#500000"), None),
        ),
        (
            &["storage.object.bar"],
            set(style(0), Some("#600000"), None),
        ),
        (
            &["storage.object.bar.baz"],
            set(style(0), Some("#600000"), None),
        ),
        (&["storage.object.bart"], set(None, None, None)),
        (&["storage.object"], set(None, None, None)),
        (&["storage"], set(None, None, None)),
        (&[""], set(None, None, None)),
        (&["bazz"], set(None, None, None)),
        (&["asdfg"], set(None, None, None)),
        (&["bar"], set(None, None, Some("#200000"))),
        (
            &["source.css", "selector", "bar"],
            set(style(bold), None, Some("#200000")),
        ),
    ];
    for (path, expected) in cases {
        assert_eq!(theme.matches(path), *expected, "{path:?}");
    }
}

#[test]
fn issue_23460_the_deepest_parent_decides() {
    let theme = theme(json!([
        { "settings": { "foreground": "#aec2e0", "background": "#14191f" } },
        {
            "name": "JSON String",
            "scope": "meta.structure.dictionary.json string.quoted.double.json",
            "settings": { "foreground": "#FF410D" }
        },
        {
            "scope": "meta.structure.dictionary.json string.quoted.double.json",
            "settings": { "foreground": "#ffffff" }
        },
        {
            "scope": "meta.structure.dictionary.value.json string.quoted.double.json",
            "settings": { "foreground": "#FF410D" }
        },
    ]));
    let path = [
        "source.json",
        "meta.structure.dictionary.json",
        "meta.structure.dictionary.value.json",
        "string.quoted.double.json",
    ];
    assert_eq!(foreground(&theme, &path), hex("#FF410D"));
}

#[test]
fn the_first_rule_without_a_scope_is_the_default() {
    let theme = theme(json!([
        { "settings": { "foreground": "#F8F8F2", "background": "#272822" } },
        { "scope": "constant", "settings": { "foreground": "#300000" } },
    ]));
    assert_eq!(theme.defaults().foreground, Color(0xf8f8f2ff));
    assert_eq!(theme.defaults().background, Color(0x272822ff));
    // A token gets its scopes' colors over the defaults.
    let style = theme.style(&["source.ts", "constant.numeric.ts"]);
    assert_eq!(style.foreground, Color(0x300000ff));
    assert_eq!(style.background, Color(0x272822ff));
}

#[test]
fn issue_38_rules_with_invalid_colors_set_no_color() {
    let theme = theme(json!([
        { "settings": { "foreground": "#F8F8F2", "background": "#272822" } },
        { "scope": "constant", "settings": { "foreground": "red", "fontStyle": "bold" } },
        { "scope": "string", "settings": { "foreground": "#12345" } },
    ]));
    assert_eq!(
        theme.matches(&["constant"]),
        Some(Match {
            font_style: Some(FontStyle(FontStyle::BOLD)),
            foreground: None,
            background: None,
        })
    );
    assert_eq!(foreground(&theme, &["string"]), None);
}

#[test]
fn a_child_combinator_needs_the_direct_parent() {
    let theme = theme(json!([
        { "settings": { "foreground": "#100000" } },
        { "scope": "a > b", "settings": { "foreground": "#200000" } },
    ]));
    assert_eq!(foreground(&theme, &["a", "b"]), hex("#200000"));
    assert_eq!(foreground(&theme, &["a", "c", "b"]), None);
}

#[test]
fn a_theme_can_be_made_from_colors() {
    let theme = TokenTheme::from_colors(
        Color(0x111111ff),
        Color(0x222222ff),
        &[
            (&["keyword"], Color(0xd8a0aeff)),
            (&["keyword.operator", "punctuation"], Color(0xa1a1aaff)),
        ],
    );
    assert_eq!(theme.defaults().foreground, Color(0x111111ff));
    assert_eq!(theme.defaults().background, Color(0x222222ff));
    let style = |path: &[&str]| theme.style(path).foreground;
    assert_eq!(
        style(&["source.rust", "keyword.control.rust"]),
        Color(0xd8a0aeff)
    );
    assert_eq!(
        style(&["source.rust", "keyword.operator.math.rust"]),
        Color(0xa1a1aaff)
    );
    assert_eq!(
        style(&["source.rust", "punctuation.semi.rust"]),
        Color(0xa1a1aaff)
    );
    assert_eq!(
        style(&["source.rust", "variable.other.rust"]),
        Color(0x111111ff)
    );
}
