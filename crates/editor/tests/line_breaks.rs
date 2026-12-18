//! Ported from VS Code 1.150.0,
//! `src/vs/editor/test/common/viewModel/monospaceLineBreaksComputer.test.ts` (MIT, Copyright (c)
//! Microsoft Corporation). Not ported: the tests of injected text and of `wrapOnEscapedLineFeeds`,
//! and the halves of "incremental" tests that start from earlier breaks, which only VS Code's
//! faster path for a resize needs. `|` marks where a row ends.

use editor::{BREAK_AFTER, BREAK_BEFORE, LineBreaks, WrapOptions, WrappingIndent, line_breaks};

struct Factory {
    before: &'static str,
    after: &'static str,
}

const DEFAULT: Factory = Factory {
    before: BREAK_BEFORE,
    after: BREAK_AFTER,
};

fn factory(before: &'static str, after: &'static str) -> Factory {
    Factory { before, after }
}

#[allow(clippy::too_many_arguments)]
fn breaks(
    factory: &Factory,
    tab_size: usize,
    column: isize,
    full_width_columns: f64,
    indent: WrappingIndent,
    keep_all: bool,
    two_cells: bool,
    text: &str,
) -> Option<LineBreaks> {
    // VS Code's -1 is "no wrapping".
    let column = usize::try_from(column).ok()?;
    let options = WrapOptions {
        column,
        tab_size,
        full_width_columns,
        two_cells,
        indent,
        keep_all,
        break_before: factory.before.into(),
        break_after: factory.after.into(),
        widths: None,
    };
    line_breaks(text, &options)
}

fn annotated(text: &str, breaks: Option<&LineBreaks>) -> String {
    let Some(breaks) = breaks else {
        return text.to_owned();
    };
    let mut out = String::new();
    for (i, c) in text.chars().enumerate() {
        if i > 0 && breaks.offsets[..breaks.offsets.len() - 1].contains(&i) {
            out.push('|');
        }
        out.push(c);
    }
    out
}

fn plain(annotated: &str) -> String {
    annotated.replace('|', "")
}

#[track_caller]
fn assert_breaks(
    factory: &Factory,
    tab_size: usize,
    column: isize,
    expected: &str,
    indent: WrappingIndent,
    keep_all: bool,
) -> Option<LineBreaks> {
    let text = plain(expected);
    let found = breaks(
        factory, tab_size, column, 2.0, indent, keep_all, false, &text,
    );
    assert_eq!(annotated(&text, found.as_ref()), expected);
    found
}

#[track_caller]
fn assert_simple(factory: &Factory, column: isize, expected: &str) {
    assert_breaks(factory, 4, column, expected, WrappingIndent::None, false);
}

/// The direct halves of `assertIncrementalLineBreaks`.
#[allow(clippy::too_many_arguments)]
#[track_caller]
fn assert_both(
    factory: &Factory,
    text: &str,
    tab_size: usize,
    column_1: isize,
    expected_1: &str,
    column_2: isize,
    expected_2: &str,
    indent: WrappingIndent,
    full_width_columns: f64,
    two_cells: bool,
) {
    assert_eq!(plain(expected_1), text);
    assert_eq!(plain(expected_2), text);
    for (column, expected) in [(column_1, expected_1), (column_2, expected_2)] {
        let found = breaks(
            factory,
            tab_size,
            column,
            full_width_columns,
            indent,
            false,
            two_cells,
            text,
        );
        assert_eq!(annotated(text, found.as_ref()), expected, "column {column}");
    }
}

#[test]
fn monospace_line_breaks_computer() {
    let factory = factory("(", "\t).");
    // Empty string
    assert_simple(&factory, 5, "");
    // No wrapping if not necessary
    assert_simple(&factory, 5, "aaa");
    assert_simple(&factory, 5, "aaaaa");
    assert_simple(&factory, -1, "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa");
    // Acts like hard wrapping if no char found
    assert_simple(&factory, 5, "aaaaa|a");
    // Honors wrapping character
    assert_simple(&factory, 5, "aaaaa|.");
    assert_simple(&factory, 5, "aaaaa|a.|aaa.|aa");
    assert_simple(&factory, 5, "aaaaa|a..|aaa.|aa");
    assert_simple(&factory, 5, "aaaaa|a...|aaa.|aa");
    assert_simple(&factory, 5, "aaaaa|a....|aaa.|aa");
    // Honors tabs when computing wrapping position
    assert_simple(&factory, 5, "\t");
    assert_simple(&factory, 5, "\t|aaa");
    assert_simple(&factory, 5, "\t|a\t|aa");
    assert_simple(&factory, 5, "aa\ta");
    assert_simple(&factory, 5, "aa\t|aa");
    // Honors wrapping before characters (& gives it priority)
    assert_simple(&factory, 5, "aaa.|aa");
    assert_simple(&factory, 5, "aaa(.|aa");
    // Honors wrapping after characters (& gives it priority)
    assert_simple(&factory, 5, "aaa))|).aaa");
    assert_simple(&factory, 5, "aaa))|).|aaaa");
    assert_simple(&factory, 5, "aaa)|().|aaa");
    assert_simple(&factory, 5, "aaa|(().|aaa");
    assert_simple(&factory, 5, "aa.|(().|aaa");
    assert_simple(&factory, 5, "aa.|(.).|aaa");
}

#[test]
fn monospace_line_breaks_computer_incremental_1() {
    let none = WrappingIndent::None;
    let same = WrappingIndent::Same;
    assert_both(
        &DEFAULT,
        "just some text and more",
        4,
        10,
        "just some |text and |more",
        15,
        "just some text |and more",
        none,
        2.0,
        false,
    );
    assert_both(
        &DEFAULT,
        "Cu scripserit suscipiantur eos, in affert pericula contentiones sed, cetero sanctus et pro. Ius vidit magna regione te, sit ei elaboraret liberavisse. Mundi verear eu mea, eam vero scriptorem in, vix in menandri assueverit. Natum definiebas cu vim. Vim doming vocibus efficiantur id. In indoctum deseruisse voluptatum vim, ad debitis verterem sed.",
        4,
        47,
        "Cu scripserit suscipiantur eos, in affert |pericula contentiones sed, cetero sanctus et |pro. Ius vidit magna regione te, sit ei |elaboraret liberavisse. Mundi verear eu mea, |eam vero scriptorem in, vix in menandri |assueverit. Natum definiebas cu vim. Vim |doming vocibus efficiantur id. In indoctum |deseruisse voluptatum vim, ad debitis verterem |sed.",
        142,
        "Cu scripserit suscipiantur eos, in affert pericula contentiones sed, cetero sanctus et pro. Ius vidit magna regione te, sit ei elaboraret |liberavisse. Mundi verear eu mea, eam vero scriptorem in, vix in menandri assueverit. Natum definiebas cu vim. Vim doming vocibus efficiantur |id. In indoctum deseruisse voluptatum vim, ad debitis verterem sed.",
        none,
        2.0,
        false,
    );
    assert_both(
        &DEFAULT,
        "An his legere persecuti, oblique delicata efficiantur ex vix, vel at graecis officiis maluisset. Et per impedit voluptua, usu discere maiorum at. Ut assum ornatus temporibus vis, an sea melius pericula. Ea dicunt oblique phaedrum nam, eu duo movet nobis. His melius facilis eu, vim malorum temporibus ne. Nec no sale regione, meliore civibus placerat id eam. Mea alii fabulas definitionem te, agam volutpat ad vis, et per bonorum nonumes repudiandae.",
        4,
        57,
        "An his legere persecuti, oblique delicata efficiantur ex |vix, vel at graecis officiis maluisset. Et per impedit |voluptua, usu discere maiorum at. Ut assum ornatus |temporibus vis, an sea melius pericula. Ea dicunt |oblique phaedrum nam, eu duo movet nobis. His melius |facilis eu, vim malorum temporibus ne. Nec no sale |regione, meliore civibus placerat id eam. Mea alii |fabulas definitionem te, agam volutpat ad vis, et per |bonorum nonumes repudiandae.",
        58,
        "An his legere persecuti, oblique delicata efficiantur ex |vix, vel at graecis officiis maluisset. Et per impedit |voluptua, usu discere maiorum at. Ut assum ornatus |temporibus vis, an sea melius pericula. Ea dicunt oblique |phaedrum nam, eu duo movet nobis. His melius facilis eu, |vim malorum temporibus ne. Nec no sale regione, meliore |civibus placerat id eam. Mea alii fabulas definitionem |te, agam volutpat ad vis, et per bonorum nonumes |repudiandae.",
        none,
        2.0,
        false,
    );
    assert_both(
        &DEFAULT,
        "\t\t\"owner\": \"vscode\",",
        4,
        14,
        "\t\t\"owner|\": |\"vscod|e\",",
        16,
        "\t\t\"owner\":| |\"vscode\"|,",
        same,
        2.0,
        false,
    );
    assert_both(
        &DEFAULT,
        "🐇👬🌖🌞🏇🍼🐇👬🌖🌞🏇🍼🐇👬🌖🌞🏇🍼🐇👬🌖🌞🏇🍼🐇&👬🌖🌞🏇🍼🐇👬🌖🌞🏇🍼🐇👬🌖🌞🏇🍼🐇👬🌖🌞🏇🍼🐇👬",
        4,
        51,
        "🐇👬🌖🌞🏇🍼🐇👬🌖🌞🏇🍼🐇👬🌖🌞🏇🍼🐇👬🌖🌞🏇🍼🐇&|👬🌖🌞🏇🍼🐇👬🌖🌞🏇🍼🐇👬🌖🌞🏇🍼🐇👬🌖🌞🏇🍼🐇👬",
        50,
        "🐇👬🌖🌞🏇🍼🐇👬🌖🌞🏇🍼🐇👬🌖🌞🏇🍼🐇👬🌖🌞🏇🍼🐇|&|👬🌖🌞🏇🍼🐇👬🌖🌞🏇🍼🐇👬🌖🌞🏇🍼🐇👬🌖🌞🏇🍼🐇👬",
        same,
        2.0,
        false,
    );
    assert_both(
        &DEFAULT,
        "🐇👬&🌞🌖",
        4,
        5,
        "🐇👬&|🌞🌖",
        4,
        "🐇👬|&|🌞🌖",
        same,
        2.0,
        false,
    );
    assert_both(
        &DEFAULT,
        "\t\tfunc('🌞🏇🍼🌞🏇🍼🐇&👬🌖🌞👬🌖🌞🏇🍼🐇👬', WrappingIndent.Same);",
        4,
        26,
        "\t\tfunc|('🌞🏇🍼🌞🏇🍼🐇&|👬🌖🌞👬🌖🌞🏇🍼🐇|👬', |WrappingIndent.|Same);",
        27,
        "\t\tfunc|('🌞🏇🍼🌞🏇🍼🐇&|👬🌖🌞👬🌖🌞🏇🍼🐇|👬', |WrappingIndent.|Same);",
        same,
        2.0,
        false,
    );
    assert_both(
        &DEFAULT,
        "factory, \"xtxtfunc(x\"🌞🏇🍼🌞🏇🍼🐇&👬🌖🌞👬🌖🌞🏇🍼🐇👬x\"",
        4,
        16,
        "factory, |\"xtxtfunc|(x\"🌞🏇🍼🌞🏇🍼|🐇&|👬🌖🌞👬🌖🌞🏇🍼|🐇👬x\"",
        17,
        "factory, |\"xtxtfunc|(x\"🌞🏇🍼🌞🏇🍼🐇|&👬🌖🌞👬🌖🌞🏇🍼|🐇👬x\"",
        same,
        2.0,
        false,
    );
}

#[test]
fn issue_95686_loop_forever() {
    let text = "\t\t\t\t\t\t<tr dmx-class:table-danger=\"(alt <= 50)\" dmx-class:table-warning=\"(alt <= 200)\" dmx-class:table-primary=\"(alt <= 400)\" dmx-class:table-info=\"(alt <= 800)\" dmx-class:table-success=\"(alt >= 400)\">";
    let every_char: String = text.chars().map(String::from).collect::<Vec<_>>().join("|");
    assert_both(
        &DEFAULT,
        text,
        4,
        179,
        "\t\t\t\t\t\t<tr dmx-class:table-danger=\"(alt <= 50)\" dmx-class:table-warning=\"(alt <= 200)\" dmx-class:table-primary=\"(alt <= 400)\" dmx-class:table-info=\"(alt <= 800)\" |dmx-class:table-success=\"(alt >= 400)\">",
        1,
        &every_char,
        WrappingIndent::Same,
        2.0,
        false,
    );
}

#[test]
fn issue_110392_crash_on_resize() {
    for two_cells in [false, true] {
        assert_both(
            &DEFAULT,
            "你好 **hello** **hello** **hello-world** hey there!",
            4,
            15,
            "你好 **hello** |**hello** |**hello-world**| hey there!",
            1,
            "你|好| |*|*|h|e|l|l|o|*|*| |*|*|h|e|l|l|o|*|*| |*|*|h|e|l|l|o|-|w|o|r|l|d|*|*| |h|e|y| |t|h|e|r|e|!",
            WrappingIndent::Same,
            1.6605405405405405,
            two_cells,
        );
    }
}

#[test]
fn cjk_and_kinsoku_shori() {
    let factory = factory("(", "\t)");
    assert_simple(&factory, 5, "aa \u{5b89}|\u{5b89}");
    assert_simple(&factory, 5, "\u{3042} \u{5b89}|\u{5b89}");
    assert_simple(&factory, 5, "\u{3042}\u{3042}|\u{5b89}\u{5b89}");
    assert_simple(&factory, 5, "aa |\u{5b89})\u{5b89}|\u{5b89}");
    assert_simple(&factory, 5, "aa \u{3042}|\u{5b89}\u{3042})|\u{5b89}");
    assert_simple(&factory, 5, "aa |(\u{5b89}aa|\u{5b89}");
}

fn wrap_with(
    text: &str,
    column: isize,
    full_width_columns: f64,
    two_cells: bool,
) -> (String, Option<LineBreaks>) {
    let factory = factory("(", "\t)");
    let found = breaks(
        &factory,
        4,
        column,
        full_width_columns,
        WrappingIndent::None,
        false,
        two_cells,
        text,
    );
    (annotated(text, found.as_ref()), found)
}

#[test]
fn two_cell_full_width_character_width() {
    let text = "\u{3042}\u{3042}\u{3042}\u{3042}";
    assert_eq!(
        wrap_with(text, 5, 3.0, false).0,
        "\u{3042}|\u{3042}|\u{3042}|\u{3042}"
    );
    assert_eq!(
        wrap_with(text, 5, 3.0, true).0,
        "\u{3042}\u{3042}|\u{3042}\u{3042}"
    );
    assert_eq!(
        wrap_with(text, 5, 2.0, false).0,
        "\u{3042}\u{3042}|\u{3042}\u{3042}"
    );
}

#[test]
fn two_cell_width_determines_whether_continuation_indentation_fits() {
    let factory = factory("(", "\t)");
    let text = "    \u{3042}\u{3042}\u{3042}";
    let indent = |column, full_width_columns, two_cells| {
        breaks(
            &factory,
            4,
            column,
            full_width_columns,
            WrappingIndent::Same,
            false,
            two_cells,
            text,
        )
        .map(|found| found.indent)
    };
    assert_eq!(indent(6, 3.0, false), Some(0));
    assert_eq!(indent(6, 3.0, true), Some(4));
    assert_eq!(indent(5, 1.0, false), Some(4));
    assert_eq!(indent(5, 1.0, true), Some(0));
}

#[test]
fn two_cell_width_uses_shared_full_width_classification() {
    let ascii = "\u{ff21}".repeat(4);
    let vai = "\u{a500}".repeat(4);
    assert_eq!(
        wrap_with(&ascii, 5, 3.0, false).0,
        "\u{ff21}|\u{ff21}|\u{ff21}|\u{ff21}"
    );
    assert_eq!(
        wrap_with(&ascii, 5, 3.0, true).0,
        "\u{ff21}\u{ff21}|\u{ff21}\u{ff21}"
    );
    assert_eq!(
        wrap_with(&vai, 5, 3.0, false).0,
        "\u{a500}|\u{a500}|\u{a500}|\u{a500}"
    );
    assert_eq!(
        wrap_with(&vai, 5, 3.0, true).0,
        "\u{a500}\u{a500}|\u{a500}\u{a500}"
    );
}

#[test]
fn two_cell_width_preserves_natural_control_character_metrics() {
    for two_cells in [false, true] {
        assert_eq!(wrap_with("\u{1}\u{1}", 4, 3.0, two_cells).0, "\u{1}|\u{1}");
        let found = wrap_with("\u{1}\t", 3, 3.0, two_cells).1.unwrap();
        assert_eq!(found.visible_columns, [3.0, 4.0]);
    }
}

#[test]
fn two_cell_width_treats_combining_marks_independently() {
    for two_cells in [false, true] {
        assert_eq!(
            wrap_with("\u{3042}\u{301}aa", 4, 3.0, two_cells).0,
            "\u{3042}|\u{301}aa"
        );
    }
}

#[test]
fn two_cell_width_supports_incremental_line_breaks() {
    assert_both(
        &DEFAULT,
        "ああああああ",
        4,
        5,
        "ああ|ああ|ああ",
        7,
        "あああ|あああ",
        WrappingIndent::None,
        3.0,
        true,
    );
    assert_both(
        &DEFAULT,
        "    ああああ",
        4,
        8,
        "    ああ|ああ",
        10,
        "    あああ|あ",
        WrappingIndent::Same,
        3.0,
        true,
    );
}

#[test]
fn wrapping_indent_same() {
    let factory = factory("", "\t ");
    assert_breaks(
        &factory,
        4,
        38,
        " *123456789012345678901234567890123456|7890",
        WrappingIndent::Same,
        false,
    );
}

#[test]
fn issue_16332_scroll_bar_overlaying_on_top_of_text() {
    let factory = factory("", "\t ");
    assert_breaks(
        &factory,
        4,
        24,
        "a/ very/long/line/of/tex|t/that/expands/beyon|d/your/typical/line/|of/code/",
        WrappingIndent::Indent,
        false,
    );
}

#[test]
fn issue_35162_wrapping_indent_not_consistently_working() {
    let factory = factory("", "\t ");
    let found = assert_breaks(
        &factory,
        4,
        24,
        "                t h i s |i s |a l |o n |g l |i n |e",
        WrappingIndent::Indent,
        false,
    );
    assert_eq!(found.unwrap().indent, 20);
}

#[test]
fn issue_75494_surrogate_pairs() {
    let factory = factory("\t", " ");
    assert_breaks(
        &factory,
        4,
        49,
        "🐇👬🌖🌞🏇🍼🐇👬🌖🌞🏇🍼🐇👬🌖🌞🏇🍼🐇👬🌖🌞🏇🍼|🐇👬🌖🌞🏇🍼🐇👬🌖🌞🏇🍼🐇👬🌖🌞🏇🍼🐇👬🌖🌞🏇🍼|🐇👬",
        WrappingIndent::Same,
        false,
    );
}

#[test]
fn issue_75494_surrogate_pairs_overrun_1() {
    assert_breaks(&DEFAULT, 4, 4, "🐇👬|&|🌞🌖", WrappingIndent::Same, false);
}

#[test]
fn issue_75494_surrogate_pairs_overrun_2() {
    assert_breaks(
        &DEFAULT,
        4,
        17,
        "factory, |\"xtxtfunc|(x\"🌞🏇🍼🌞🏇🍼🐇|&👬🌖🌞👬🌖🌞🏇🍼|🐇👬x\"",
        WrappingIndent::Same,
        false,
    );
}

#[test]
fn wrapping_indent_deep_indent() {
    let factory = factory("", "\t ");
    let found = assert_breaks(
        &factory,
        4,
        26,
        "        W e A r e T e s t |i n g D e |e p I n d |e n t a t |i o n",
        WrappingIndent::DeepIndent,
        false,
    );
    assert_eq!(found.unwrap().indent, 16);
}

#[test]
fn issue_33366_word_wrap_around_punctuation() {
    assert_breaks(
        &DEFAULT,
        4,
        23,
        "this is a line of |text, text that sits |on a line",
        WrappingIndent::Same,
        false,
    );
}

#[test]
fn issue_152773_bracket_followed_by_comma() {
    assert_breaks(
        &DEFAULT,
        4,
        24,
        "this is a line of |(text), text that sits |on a line",
        WrappingIndent::Same,
        false,
    );
}

#[test]
fn issue_112382_control_characters() {
    assert_breaks(
        &DEFAULT,
        4,
        6,
        "\u{6}\u{6}\u{6}|\u{6}\u{6}\u{6}",
        WrappingIndent::Same,
        false,
    );
}

#[test]
fn cjk_word_break_normal() {
    assert_breaks(&DEFAULT, 4, 5, "你好|1111", WrappingIndent::Same, false);
}

#[test]
fn cjk_word_break_keep_all() {
    assert_breaks(&DEFAULT, 4, 8, "你好1111", WrappingIndent::Same, true);
}

// Not from VS Code: `editor.wrappingStrategy` `advanced` measures chars.

#[test]
fn measured_widths_move_the_breaks() {
    let text = "iiii mmmm iiii";
    let simple = WrapOptions::new(10);
    assert_eq!(
        annotated(text, line_breaks(text, &simple).as_ref()),
        "iiii mmmm |iiii"
    );
    // `m` drawn twice as wide as `n`, `i` half as wide.
    let measure = |c: char| match c {
        'm' => 2.0,
        'i' => 0.5,
        _ => 1.0,
    };
    let advanced = WrapOptions {
        widths: Some(editor::CharWidths {
            key: "test".into(),
            measure: std::rc::Rc::new(measure),
        }),
        ..WrapOptions::new(10)
    };
    // 2 + 1 = 3 columns before "mmmm", which takes 8.
    assert_eq!(
        annotated(text, line_breaks(text, &advanced).as_ref()),
        "iiii |mmmm |iiii"
    );
}
