#[cfg(test)]
mod tests {
    use crate::{Block, Options, parse};

    fn one(text: &str) -> Block {
        parse(text, &Options::default()).remove(0)
    }

    // `previewNodeEquality.test.ts`

    #[test]
    fn detects_text_moving_around_otherwise_identical_inline_elements() {
        let same = |left: &str, right: &str| one(left).same(&one(right));
        let link = "[hello](https://example.com)";
        assert!(!same(&format!("hello {link}"), &format!("{link} hello")));
        assert!(!same("hello **hello**", "**hello** hello"));
        assert!(!same("*a*", "*b*"));
        // The same block, two lines further down.
        let moved = parse(&format!("x\n\nhello {link}"), &Options::default()).remove(1);
        let first = one(&format!("hello {link}"));
        assert_ne!(first.line, moved.line);
        assert!(first.same(&moved));
        assert!(same(
            "<details open><summary>Summary</summary></details>",
            "<details><summary>Summary</summary></details>"
        ));
    }

    // Our own.

    #[test]
    fn what_is_in_lists_quotes_and_tables_counts() {
        let same = |left: &str, right: &str| one(left).same(&one(right));
        assert!(same("- a\n- b\n", "- a\n- b\n"));
        assert!(!same("- a\n- b\n", "- a\n- c\n"));
        assert!(!same("1. a\n", "2. a\n"));
        assert!(!same("> a\n", "> b\n"));
        assert!(!same("|a|\n|-|\n|1|\n", "|a|\n|-|\n|2|\n"));
        assert!(!same("```js\na\n```", "```ts\na\n```"));
    }
}
