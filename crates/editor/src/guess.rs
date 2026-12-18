//! Guesses how a text is indented. Follows VS Code 1.150.0's
//! `src/vs/editor/common/model/indentationGuesser.ts`.

use std::borrow::Cow;

use buffer::TextBuffer;

/// Only this many lines are looked at, and this many characters of a line.
const MAX_LINES: usize = 10_000;
const MAX_CHARS: usize = 1_000;
/// Widths that can be guessed. With equal scores the first wins.
const WIDTHS: [usize; 7] = [2, 4, 6, 8, 3, 5, 7];

/// Guesses the tab size and whether to indent with spaces. What the text does not tell stays as
/// given.
pub(crate) fn guess_indentation(
    buffer: &TextBuffer,
    tab_size: usize,
    insert_spaces: bool,
) -> (usize, bool) {
    let (mut with_tabs, mut with_spaces) = (0, 0);
    // How often the indentation changed by this many spaces.
    let mut scores = [0_usize; 9];
    let mut previous = (Cow::Borrowed(""), 0);

    for line in 1..=buffer.line_count().min(MAX_LINES) {
        let text = buffer.line_prefix(line, MAX_CHARS);
        let Some(indentation) = text.find(|c| c != ' ' && c != '\t') else {
            continue;
        };
        let blank = &text[..indentation];
        if blank.contains('\t') {
            with_tabs += 1;
        } else if blank.len() > 1 {
            with_spaces += 1;
        }
        let (change, aligned) = difference((&previous.0, previous.1), (&text, indentation));
        // `const a = 1,` with `b = 2` right below `a` says nothing. But `- item` with another
        // item below its text does, when the step is the one expected.
        if aligned && !(insert_spaces && tab_size == change) {
            continue;
        }
        if let Some(score) = scores.get_mut(change) {
            *score += 1;
        }
        previous = (text, indentation);
    }

    let insert_spaces = if with_tabs == with_spaces {
        insert_spaces
    } else {
        with_tabs < with_spaces
    };
    if !insert_spaces {
        return (tab_size, false);
    }
    let (mut best, mut guess) = (0, tab_size);
    for width in WIDTHS {
        if scores[width] > best {
            (best, guess) = (scores[width], width);
        }
    }
    // Deeper nesting in a file with steps of 2 often looks like steps of 4.
    if guess == 4 && scores[2] > 0 && scores[2] * 3 >= scores[4] * 2 {
        guess = 2;
    }
    (guess, true)
}

/// By how many spaces, or spaces per tab, the indentation of two lines differs, and whether that
/// looks like text aligned with the line before. Each line comes with the length of its
/// indentation.
fn difference((a, a_len): (&str, usize), (b, b_len): (&str, usize)) -> (usize, bool) {
    let (a_blank, b_blank) = (&a.as_bytes()[..a_len], &b.as_bytes()[..b_len]);
    let same = a_blank.iter().zip(b_blank).take_while(|(a, b)| a == b);
    let same = same.count();
    let count = |blank: &[u8]| {
        let spaces = blank.iter().filter(|byte| **byte == b' ').count();
        (spaces, blank.len() - spaces)
    };
    let (a_spaces, a_tabs) = count(&a_blank[same..]);
    let (b_spaces, b_tabs) = count(&b_blank[same..]);
    if (a_spaces > 0 && a_tabs > 0) || (b_spaces > 0 && b_tabs > 0) {
        return (0, false);
    }
    let (tabs, spaces) = (a_tabs.abs_diff(b_tabs), a_spaces.abs_diff(b_spaces));
    if tabs > 0 {
        let per_tab = if spaces % tabs == 0 { spaces / tabs } else { 0 };
        return (per_tab, false);
    }
    let aligned = spaces > 0
        && b_spaces > 0
        && a.as_bytes().get(b_spaces - 1) == Some(&b' ')
        && b.as_bytes().get(b_spaces).is_some_and(|byte| *byte != b' ')
        && a.ends_with(',');
    (spaces, aligned)
}

/// Ported from VS Code 1.150.0 (MIT, Copyright (c) Microsoft Corporation):
/// `src/vs/editor/test/common/model/textModel.test.ts`.
#[cfg(test)]
mod tests {
    use buffer::Eol;

    use super::*;

    #[test]
    fn the_pickers_set_the_indentation_and_detect_it_again() {
        let buffer = TextBuffer::new(
            "a
  b
",
            Eol::Lf,
        );
        let mut editor = crate::Editor::new(buffer, crate::EditorOptions::default());
        let indentation = |editor: &crate::Editor| {
            let options = editor.options();
            (
                options.tab_size,
                editor.indent_size(),
                options.insert_spaces,
            )
        };
        assert_eq!(indentation(&editor), (2, 2, true));
        editor.set_indentation(8, Some(false));
        assert_eq!(indentation(&editor), (8, 8, false));
        // The display size alone.
        editor.set_indentation(3, None);
        assert_eq!(indentation(&editor), (3, 8, false));
        editor.detect_indentation();
        assert_eq!(indentation(&editor), (2, 2, true));
    }

    fn guess(text: &str, tab_size: usize, insert_spaces: bool) -> (usize, bool) {
        guess_indentation(&TextBuffer::new(text, Eol::Lf), tab_size, insert_spaces)
    }

    /// Checks the guess. `None` is what the text does not tell.
    #[track_caller]
    fn check(insert_spaces: Option<bool>, tab_size: Option<usize>, text: &str) {
        for (size, spaces) in [(13_370, true), (13_371, false)] {
            let expected = (tab_size.unwrap_or(size), insert_spaces.unwrap_or(spaces));
            assert_eq!(guess(text, size, spaces), expected, "{text:?}");
        }
    }

    /// Lines of an `x` with these indentations. A number is that many spaces.
    fn lines(indentations: &[&str]) -> String {
        let line = |text: &&str| match text.parse::<usize>() {
            Ok(spaces) => " ".repeat(spaces) + "x",
            Err(_) => format!("{text}x"),
        };
        indentations.iter().map(line).collect::<Vec<_>>().join("\n")
    }

    #[test]
    fn tabs_or_spaces() {
        check(None, None, &lines(&["0"; 7]));
        check(
            Some(false),
            None,
            &lines(&["\t", "0", "0", "0", "0", "0", "0"]),
        );
        check(
            Some(true),
            Some(2),
            &lines(&["2", "0", "0", "0", "0", "0", "0"]),
        );
        check(Some(false), None, &lines(&["\t"; 7]));
        // As many with tabs as with spaces: the width is a guess only for spaces.
        let half = lines(&["\t", "2", "\t", "2", "\t", "2", "\t", "2"]);
        assert_eq!(guess(&half, 13_370, true), (2, true));
        assert_eq!(guess(&half, 13_371, false), (13_371, false));
        for text in [
            lines(&["\t", "1", "\t", "1", "\t", "1", "\t", "1"]),
            lines(&["\t", "\t", "2", "\t", "2", "\t", "2", "\t", "2"]),
            lines(&["\t", "\t", "0", "\t", "0", "\t", "0", "\t", "2"]),
            lines(&["\t", "\t", "0", "\t", "0", "\t", "0", "\t", "4"]),
            lines(&["\t", "\t", "0", "\t", "0", "\t", "2", "\t", "4"]),
            lines(&["\t ", " \t ", "\t"]),
            lines(&["\t", "\t    "]),
        ] {
            check(Some(false), None, &text);
        }
        // Issue #70832.
        let text = lines(&[
            "0", "0", "0", "0", "\t", "\t\t", "4", "\t\t", "\t", "\t\t", "\t", "\t", "\t", "\t",
            "0",
        ]);
        check(Some(false), None, &text);
    }

    #[test]
    fn the_width() {
        // One space is never a step, and lines with only spaces do not count.
        check(
            None,
            None,
            &lines(&["0", "1", "1", "1", "1", "1", "1", "1"]),
        );
        check(None, None, "\n  \n    \n      \n        ");
        check(
            Some(true),
            None,
            &lines(&["0", "10", "1", "1", "1", "1", "1", "1"]),
        );
        for (width, part) in [
            (3, &["0", "3", "3", "4"][..]),
            (5, &["0", "5", "5", "4"]),
            (2, &["0", "2", "2", "2", "2"]),
            (2, &["0", "2", "2"]),
            (2, &["0", "2", "4"]),
            (2, &["0", "2", "2", "4"]),
            (2, &["0", "2", "2", "4", "4"]),
            (2, &["0", "2", "4", "4"]),
            (4, &["0", "4", "4"]),
            (2, &["0", "2", "4", "4", "6"]),
            (4, &["0", "4", "4", "4", "5", "8"]),
            (4, &["0", "0", "4", "4", "5", "8", "8"]),
        ] {
            check(Some(true), Some(width), &lines(&part.repeat(3)));
        }
        let sevens = ["0", "7", "7", "5", "0", "7", "7", "4", "0", "7", "7", "4"];
        check(Some(true), Some(7), &lines(&sevens));
        check(
            Some(true),
            Some(2),
            &lines(&["0", "2", "4", "4", "6", "6", "8"]),
        );
        check(
            Some(true),
            Some(3),
            &lines(&["0", "1", "1", "1", "1", "1", "0", "3", "4", "4"]),
        );
    }

    #[test]
    fn issues_with_real_texts() {
        // Issue #44991.
        let python = "a = 10\nb = 5\nif a > 10:\n    a += 1\n    if b > 5:\n        b += 1\n        b += 1\n        b += 1\n# one\n# two\n# three\n        b += 1\n        b += 1\n        b += 1";
        check(Some(true), Some(4), python);
        // Issue #55818.
        let aligned = "\n/* REQUIRE */\n\nconst foo = require ( 'foo' ),\n      bar = require ( 'bar' );\n\n/* MY FN */\n\nfunction myFn () {\n\n  const asd = 1,\n        dsa = 2;\n\n  return bar ( foo ( asd ) );\n\n}\n\n/* EXPORT */\n\nmodule.exports = myFn;\n";
        check(Some(true), Some(2), aligned);
        // Issue #62143.
        check(Some(true), Some(2), "x\nx\n  x\n  x");
        check(Some(true), Some(2), "x\n  - item2\n  - item3");
        for text in [
            "x x\n  x\n  x",
            "x x\n  x\n  x\n    x",
            "<!--test1.md -->\n- item1\n  - item2\n    - item3",
        ] {
            assert_eq!(guess(text, 2, true), (2, true), "{text:?}");
        }
        // Issue #84217.
        check(Some(true), Some(4), "def main():\n    print('hello')");
        let nested = "def main():\n    with open('foo') as fp:\n        print(fp.read())";
        check(Some(true), Some(4), nested);
        // Issue #65668, shortened.
        let yaml = "jobs:\n  build:\n    docker:\n      - image\n\n  steps:\n    - checkout\n\n    - restore_cache:\n        keys:\n          - v1\n\n    - run:\n        name: dep\n\n    - run:\n        name: Build";
        check(Some(true), Some(2), yaml);
        // Issue #249040.
        let mixed = "function foo() {\n    let a = 1;\n    let b = 2;\n    if (true) {\n        console.log(a);\n        console.log(b);\n    }\n    const obj = {\n      x: 1,\n      y: 2\n    };\n    return obj;\n}";
        check(Some(true), Some(4), mixed);
    }
}
