//! Whether two parts of a document show the same, wherever they are in it: an edit draws only what
//! it changed. VS Code 1.150.0's
//! `extensions/markdown-language-features/src/util/previewNodeEquality.ts` (MIT, Copyright (c)
//! Microsoft Corporation).

use crate::{Block, BlockKind, Item};

impl Block {
    /// `areNodesEqual`: the lines do not count, nor whether the user opened a `<details>`.
    pub fn same(&self, other: &Block) -> bool {
        self.ids == other.ids && self.align == other.align && same_kind(&self.kind, &other.kind)
    }
}

impl Item {
    /// The same for an item of a list.
    pub fn same(&self, other: &Item) -> bool {
        all_same(&self.blocks, &other.blocks)
    }
}

fn all_same(left: &[Block], right: &[Block]) -> bool {
    left.len() == right.len() && left.iter().zip(right).all(|(left, right)| left.same(right))
}

fn same_kind(left: &BlockKind, right: &BlockKind) -> bool {
    match (left, right) {
        (BlockKind::Quote(left), BlockKind::Quote(right)) => all_same(left, right),
        (BlockKind::List(left), BlockKind::List(right)) => {
            left.start == right.start
                && left.items.len() == right.items.len()
                && left
                    .items
                    .iter()
                    .zip(&right.items)
                    .all(|(left, right)| left.same(right))
        }
        (BlockKind::Table(left), BlockKind::Table(right)) => {
            left.front_matter == right.front_matter
                && left.rows.len() == right.rows.len()
                && left.rows.iter().zip(&right.rows).all(|(left, right)| {
                    left.head == right.head
                        && left.cells.len() == right.cells.len()
                        && left.cells.iter().zip(&right.cells).all(|(left, right)| {
                            left.header == right.header
                                && left.columns == right.columns
                                && all_same(&left.blocks, &right.blocks)
                        })
                })
        }
        (BlockKind::Details(left), BlockKind::Details(right)) => {
            all_same(&left.summary, &right.summary) && all_same(&left.blocks, &right.blocks)
        }
        _ => left == right,
    }
}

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
