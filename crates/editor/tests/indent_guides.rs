//! VS Code 1.150.0's `TextModel.getLineIndentGuide` suite in
//! `src/vs/editor/test/common/model/textModelWithTokens.test.ts` (MIT, Copyright (c) Microsoft
//! Corporation): the guides of each line, and the active guide on each line.

use buffer::{Eol, TextBuffer};
use editor::{ActiveIndentGuide, active_indent_guide, line_indent_guides};

/// Per line: its guides, the start, end and level of the active guide there, and its text.
type Line<'a> = (usize, usize, usize, usize, &'a str);

/// With VS Code's test model, whose tabs are 4 wide.
#[track_caller]
fn assert_indent_guides(lines: &[Line], indent_size: usize) {
    let text: Vec<&str> = lines.iter().map(|line| line.4).collect();
    let buffer = TextBuffer::new(&text.join("\n"), Eol::Lf);
    let count = buffer.line_count();
    let guides = line_indent_guides(&buffer, 1..count + 1, 4, indent_size);
    let actual: Vec<Line> = (1..=count)
        .map(|line| {
            let active = active_indent_guide(&buffer, line, 1, count, 4, indent_size);
            (
                guides[line - 1],
                active.start,
                active.end,
                active.indent,
                text[line - 1],
            )
        })
        .collect();
    assert_eq!(actual, lines);
}

#[test]
fn getlineindentguide_one_level_2() {
    // getLineIndentGuide one level 2
    assert_indent_guides(
        &[
            (0, 2, 4, 1, "A"),
            (1, 2, 4, 1, "  A"),
            (1, 2, 4, 1, "  A"),
            (1, 2, 4, 1, "  A"),
        ],
        2,
    );
}

#[test]
fn getlineindentguide_two_levels() {
    // getLineIndentGuide two levels
    assert_indent_guides(
        &[
            (0, 2, 5, 1, "A"),
            (1, 2, 5, 1, "  A"),
            (1, 4, 5, 2, "  A"),
            (2, 4, 5, 2, "    A"),
            (2, 4, 5, 2, "    A"),
        ],
        2,
    );
}

#[test]
fn getlineindentguide_three_levels() {
    // getLineIndentGuide three levels
    assert_indent_guides(
        &[
            (0, 2, 4, 1, "A"),
            (1, 3, 4, 2, "  A"),
            (2, 4, 4, 3, "    A"),
            (3, 4, 4, 3, "      A"),
            (0, 5, 5, 0, "A"),
        ],
        2,
    );
}

#[test]
fn getlineindentguide_decreasing_indent() {
    // getLineIndentGuide decreasing indent
    assert_indent_guides(
        &[
            (2, 1, 1, 2, "    A"),
            (1, 1, 1, 2, "  A"),
            (0, 1, 2, 1, "A"),
        ],
        2,
    );
}

#[test]
fn getlineindentguide_java() {
    // getLineIndentGuide Java
    assert_indent_guides(
        &[
            (0, 2, 9, 1, "class A {"),
            (1, 3, 4, 2, "  void foo() {"),
            (2, 3, 4, 2, "    console.log(1);"),
            (2, 3, 4, 2, "    console.log(2);"),
            (1, 3, 4, 2, "  }"),
            (1, 2, 9, 1, ""),
            (1, 8, 8, 2, "  void bar() {"),
            (2, 8, 8, 2, "    console.log(3);"),
            (1, 8, 8, 2, "  }"),
            (0, 2, 9, 1, "}"),
            (0, 12, 12, 1, "interface B {"),
            (1, 12, 12, 1, "  void bar();"),
            (0, 12, 12, 1, "}"),
        ],
        2,
    );
}

#[test]
fn getlineindentguide_javadoc() {
    // getLineIndentGuide Javadoc
    assert_indent_guides(
        &[
            (0, 2, 3, 1, "/**"),
            (1, 2, 3, 1, " * Comment"),
            (1, 2, 3, 1, " */"),
            (0, 5, 6, 1, "class A {"),
            (1, 5, 6, 1, "  void foo() {"),
            (1, 5, 6, 1, "  }"),
            (0, 5, 6, 1, "}"),
        ],
        2,
    );
}

#[test]
fn getlineindentguide_whitespace() {
    // getLineIndentGuide Whitespace
    assert_indent_guides(
        &[
            (0, 2, 7, 1, "class A {"),
            (1, 2, 7, 1, ""),
            (1, 4, 5, 2, "  void foo() {"),
            (2, 4, 5, 2, "    "),
            (2, 4, 5, 2, "    return 1;"),
            (1, 4, 5, 2, "  }"),
            (1, 2, 7, 1, "      "),
            (0, 2, 7, 1, "}"),
        ],
        2,
    );
}

#[test]
fn getlineindentguide_tabs() {
    // getLineIndentGuide Tabs
    assert_indent_guides(
        &[
            (0, 2, 7, 1, "class A {"),
            (1, 2, 7, 1, "\t\t"),
            (1, 4, 5, 2, "\tvoid foo() {"),
            (2, 4, 5, 2, "\t \t//hello"),
            (2, 4, 5, 2, "\t    return 2;"),
            (1, 4, 5, 2, "  \t}"),
            (1, 2, 7, 1, "      "),
            (0, 2, 7, 1, "}"),
        ],
        4,
    );
}

#[test]
fn getlineindentguide_checker_ts() {
    // getLineIndentGuide checker.ts
    assert_indent_guides(
        &[
            (0, 1, 1, 0, "/// <reference path=\"binder.ts\"/>"),
            (0, 2, 2, 0, ""),
            (0, 3, 3, 0, "/* @internal */"),
            (0, 5, 16, 1, "namespace ts {"),
            (1, 5, 16, 1, "    let nextSymbolId = 1;"),
            (1, 5, 16, 1, "    let nextNodeId = 1;"),
            (1, 5, 16, 1, "    let nextMergeId = 1;"),
            (1, 5, 16, 1, "    let nextFlowId = 1;"),
            (1, 5, 16, 1, ""),
            (
                1,
                11,
                15,
                2,
                "    export function getNodeId(node: Node): number {",
            ),
            (2, 12, 13, 3, "        if (!node.id) {"),
            (3, 12, 13, 3, "            node.id = nextNodeId;"),
            (3, 12, 13, 3, "            nextNodeId++;"),
            (2, 12, 13, 3, "        }"),
            (2, 11, 15, 2, "        return node.id;"),
            (1, 11, 15, 2, "    }"),
            (0, 5, 16, 1, "}"),
        ],
        4,
    );
}

#[test]
fn issue_8425_missing_indentation_lines_for_first_level_indentation() {
    // issue #8425 - Missing indentation lines for first level indentation
    assert_indent_guides(
        &[
            (1, 2, 3, 2, "\tindent1"),
            (2, 2, 3, 2, "\t\tindent2"),
            (2, 2, 3, 2, "\t\tindent2"),
            (1, 2, 3, 2, "\tindent1"),
        ],
        4,
    );
}

#[test]
fn issue_8952_indentation_guide_lines_going_through_text_on_yml_file() {
    // issue #8952 - Indentation guide lines going through text on .yml file
    assert_indent_guides(
        &[
            (0, 2, 5, 1, "properties:"),
            (1, 3, 5, 2, "    emailAddress:"),
            (2, 3, 5, 2, "        - bla"),
            (2, 5, 5, 3, "        - length:"),
            (3, 5, 5, 3, "            max: 255"),
            (0, 6, 6, 0, "getters:"),
        ],
        4,
    );
}

#[test]
fn issue_11892_indent_guides_look_funny() {
    // issue #11892 - Indent guides look funny
    assert_indent_guides(
        &[
            (0, 2, 7, 1, "function test(base) {"),
            (1, 3, 6, 2, "\tswitch (base) {"),
            (2, 4, 4, 3, "\t\tcase 1:"),
            (3, 4, 4, 3, "\t\t\treturn 1;"),
            (2, 6, 6, 3, "\t\tcase 2:"),
            (3, 6, 6, 3, "\t\t\treturn 2;"),
            (1, 2, 7, 1, "\t}"),
            (0, 2, 7, 1, "}"),
        ],
        4,
    );
}

#[test]
fn issue_12398_problem_in_indent_guidelines() {
    // issue #12398 - Problem in indent guidelines
    assert_indent_guides(
        &[
            (2, 2, 2, 3, "\t\t.bla"),
            (3, 2, 2, 3, "\t\t\tlabel(for)"),
            (0, 3, 3, 0, "include script"),
        ],
        4,
    );
}

#[test]
fn tweaks_no_active() {
    // tweaks - no active
    assert_indent_guides(&[(0, 1, 1, 0, "A"), (0, 2, 2, 0, "A")], 2);
}

#[test]
fn tweaks_inside_scope() {
    // tweaks - inside scope
    assert_indent_guides(&[(0, 2, 2, 1, "A"), (1, 2, 2, 1, "  A")], 2);
}

#[test]
fn tweaks_scope_start() {
    // tweaks - scope start
    assert_indent_guides(
        &[(0, 2, 2, 1, "A"), (1, 2, 2, 1, "  A"), (0, 2, 2, 1, "A")],
        2,
    );
}

#[test]
fn tweaks_empty_line() {
    // tweaks - empty line
    assert_indent_guides(
        &[
            (0, 2, 4, 1, "A"),
            (1, 2, 4, 1, "  A"),
            (1, 2, 4, 1, ""),
            (1, 2, 4, 1, "  A"),
            (0, 2, 4, 1, "A"),
        ],
        2,
    );
}

#[test]
fn issue_49173() {
    // issue #49173
    let buffer = TextBuffer::new(
        &[
            "class A {",
            "\tpublic m1(): void {",
            "\t}",
            "\tpublic m2(): void {",
            "\t}",
            "\tpublic m3(): void {",
            "\t}",
            "\tpublic m4(): void {",
            "\t}",
            "\tpublic m5(): void {",
            "\t}",
            "}",
        ]
        .join("\n"),
        Eol::Lf,
    );
    let actual = active_indent_guide(&buffer, 2, 4, 9, 4, 4);
    assert_eq!(
        actual,
        ActiveIndentGuide {
            start: 2,
            end: 9,
            indent: 1
        }
    );
}

mod rows {
    use buffer::{Eol, TextBuffer};
    use editor::{Editor, EditorOptions, WrapOptions, WrappingIndent};

    fn wrapped(lines: &[&str], indent: WrappingIndent) -> Editor {
        let options = EditorOptions {
            detect_indentation: false,
            tab_size: 2,
            ..EditorOptions::default()
        };
        let mut editor = Editor::new(TextBuffer::new(&lines.join("\n"), Eol::Lf), options);
        let mut wrap = WrapOptions::new(10);
        wrap.indent = indent;
        editor.set_wrap(Some(wrap));
        editor
    }

    const TEXT: &[&str] = &["a {", "  bbbb cccc dddd", "}"];

    /// `getViewLinesIndentGuides`: rows a line wraps to that start at the left edge show no
    /// guides.
    #[test]
    fn wrapped_rows_at_the_left_edge_block_the_guides() {
        let editor = wrapped(TEXT, WrappingIndent::None);
        let rows = editor.view_row_count();
        assert!(rows > 3, "the second line wraps");
        let mut expected = vec![0; rows];
        expected[1] = 1;
        assert_eq!(editor.row_indent_guides(1..rows + 1), expected);
    }

    #[test]
    fn wrapped_rows_with_an_indent_show_the_guides() {
        let editor = wrapped(TEXT, WrappingIndent::Same);
        let rows = editor.view_row_count();
        assert!(rows > 3, "the second line wraps");
        let mut expected = vec![1; rows];
        expected[0] = 0;
        expected[rows - 1] = 0;
        assert_eq!(editor.row_indent_guides(1..rows + 1), expected);
    }

    #[test]
    fn rows_after_folded_lines_show_their_own_guides() {
        let options = EditorOptions {
            detect_indentation: false,
            tab_size: 2,
            ..EditorOptions::default()
        };
        let lines = ["a {", "  b {", "    c", "  }", "  d", "}"];
        let mut editor = Editor::new(TextBuffer::new(&lines.join("\n"), Eol::Lf), options);
        editor.refresh_folds();
        editor.toggle_folds_at(&[2]);
        assert_eq!(editor.hidden_ranges(), [(3, 3)]);
        assert_eq!(editor.view_row_count(), 5);
        assert_eq!(editor.row_indent_guides(1..6), [0, 1, 1, 1, 0]);
    }
}

mod settings {
    use buffer::{Eol, Position, Selection, TextBuffer};
    use editor::{ActiveIndentGuide, Editor, EditorOptions, HighlightActiveIndentation};

    fn open(options: EditorOptions) -> Editor {
        let options = EditorOptions {
            detect_indentation: false,
            tab_size: 2,
            ..options
        };
        let lines = ["a {", "  b", "  c", "}"];
        let mut editor = Editor::new(TextBuffer::new(&lines.join("\n"), Eol::Lf), options);
        let at = Position::new(3, 1);
        editor.set_selections(&[Selection::new(at, at)]);
        editor
    }

    #[test]
    fn the_active_guide_is_at_the_primary_cursor() {
        let editor = open(EditorOptions::default());
        let guide = ActiveIndentGuide {
            start: 2,
            end: 3,
            indent: 1,
        };
        assert_eq!(editor.active_indent_guide(1..5), Some(guide));
    }

    #[test]
    fn settings_turn_the_guides_off() {
        let editor = open(EditorOptions {
            highlight_active_indentation: HighlightActiveIndentation::Off,
            ..EditorOptions::default()
        });
        assert_eq!(editor.active_indent_guide(1..5), None);
        assert_eq!(editor.indent_guides(1..5), [0, 1, 1, 0]);

        let editor = open(EditorOptions {
            indent_guides: false,
            ..EditorOptions::default()
        });
        assert_eq!(editor.active_indent_guide(1..5), None);
        assert_eq!(editor.indent_guides(1..5), [0, 0, 0, 0]);
    }
}
