#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Options, parse};

    fn blocks(text: &str) -> Vec<Block> {
        parse(text, &Options::default())
    }

    fn plain(text: &str) -> Inline {
        Inline::Text(text.into(), Style::default())
    }

    fn styled(text: &str, set: impl Fn(&mut Style)) -> Inline {
        let mut style = Style::default();
        set(&mut style);
        Inline::Text(text.into(), style)
    }

    fn texts(blocks: &[Block]) -> Vec<&BlockKind> {
        blocks.iter().map(|block| &block.kind).collect()
    }

    #[test]
    fn markdown_makes_blocks_with_lines_and_ids() {
        let blocks = blocks("# Title\n\nSome *text* and\n**more** `code`.\n");
        assert_eq!(blocks[0].line, Some(0));
        assert_eq!(blocks[0].ids, ["title"]);
        assert_eq!(blocks[0].kind, BlockKind::Heading(1, vec![plain("Title")]));
        assert_eq!(blocks[1].line, Some(2));
        assert_eq!(
            blocks[1].kind,
            BlockKind::Paragraph(vec![
                plain("Some "),
                styled("text", |s| s.italic = true),
                plain(" and "),
                styled("more", |s| s.bold = true),
                plain(" "),
                styled("code", |s| s.code = true),
                plain("."),
            ])
        );
    }

    #[test]
    fn lists_have_their_numbers_and_items_with_blocks() {
        let blocks = blocks("3. a\n4. b\n   - c\n\n   d\n");
        let BlockKind::List(list) = &blocks[0].kind else {
            panic!("{blocks:?}");
        };
        assert_eq!(list.start, Some(3));
        assert_eq!(list.items.len(), 2);
        assert_eq!(list.items[1].line, Some(1));
        assert!(matches!(
            texts(&list.items[1].blocks)[..],
            [
                BlockKind::Paragraph(_),
                BlockKind::List(List { start: None, .. }),
                BlockKind::Paragraph(_)
            ]
        ));
    }

    #[test]
    fn a_tight_list_has_text_and_no_paragraphs() {
        let blocks = blocks("- a\n- b\n");
        let BlockKind::List(list) = &blocks[0].kind else {
            panic!("{blocks:?}");
        };
        assert_eq!(
            texts(&list.items[0].blocks),
            [&BlockKind::Text(vec![plain("a")])]
        );
    }

    #[test]
    fn code_keeps_its_text_and_language() {
        let blocks = blocks("```rust\nfn a() {\n    <b>\n}\n```\n");
        assert_eq!(blocks[0].line, Some(0));
        assert_eq!(
            blocks[0].kind,
            BlockKind::Code {
                language: Some("rust".into()),
                text: "fn a() {\n    <b>\n}".into()
            }
        );
    }

    #[test]
    fn tables_have_a_head_and_sides() {
        let blocks = blocks("| a | b |\n|:-:|---|\n| 1 | 2 |\n");
        let BlockKind::Table(table) = &blocks[0].kind else {
            panic!("{blocks:?}");
        };
        assert!(!table.front_matter);
        assert_eq!(table.rows.len(), 2);
        assert!(table.rows[0].head && !table.rows[1].head);
        assert_eq!(table.rows[1].line, Some(2));
        let cell = &table.rows[1].cells[0];
        assert_eq!(cell.blocks[0].align, Align::Center);
        assert_eq!(cell.blocks[0].kind, BlockKind::Text(vec![plain("1")]));
        assert_eq!(table.rows[1].cells[1].blocks[0].align, Align::Left);
        assert!(table.rows[0].cells[0].header);
    }

    #[test]
    fn a_centered_div_centers_the_markdown_in_it() {
        let text = "<div align=\"center\">\n\n# Logo\n\n<img src=\"a.png\" width=\"200\" alt=\"A\">\n\n</div>\n\nafter\n";
        let blocks = blocks(text);
        assert_eq!(blocks[0].align, Align::Center);
        assert!(matches!(blocks[0].kind, BlockKind::Heading(1, _)));
        assert_eq!(blocks[1].align, Align::Center);
        let (BlockKind::Paragraph(inlines) | BlockKind::Text(inlines)) = &blocks[1].kind else {
            panic!("{blocks:?}");
        };
        assert_eq!(
            inlines[..],
            [Inline::Image(Image {
                src: "a.png".into(),
                alt: "A".into(),
                width: Some(Length::Pixels(200.0)),
                ..Image::default()
            })]
        );
        assert_eq!(blocks[2].align, Align::Left);
        assert_eq!(blocks[2].line, Some(8));
    }

    #[test]
    fn raw_html_has_its_line() {
        let blocks = blocks("a\n\n<p align=\"right\">b<br>c</p>\n");
        assert_eq!(blocks[1].line, Some(2));
        assert_eq!(blocks[1].align, Align::Right);
        assert_eq!(
            blocks[1].kind,
            BlockKind::Paragraph(vec![plain("b"), Inline::Break, plain("c")])
        );
    }

    #[test]
    fn details_have_a_summary_and_markdown() {
        let text = "<details open>\n<summary><b>More</b></summary>\n\n- a\n\n</details>\n\nb\n";
        let blocks = blocks(text);
        assert_eq!(blocks.len(), 2);
        let BlockKind::Details(details) = &blocks[0].kind else {
            panic!("{blocks:?}");
        };
        assert!(details.open);
        assert_eq!(
            texts(&details.summary),
            [&BlockKind::Text(vec![styled("More", |s| s.bold = true)])]
        );
        assert!(matches!(details.blocks[0].kind, BlockKind::List(_)));
    }

    #[test]
    fn keys_and_small_text_are_marked() {
        let blocks = blocks("<kbd>Ctrl</kbd> x<sup>2</sup> H<sub>2</sub>O <u>u</u> ~~s~~");
        let BlockKind::Paragraph(inlines) = &blocks[0].kind else {
            panic!("{blocks:?}");
        };
        assert_eq!(inlines[0], styled("Ctrl", |s| s.keyboard = true));
        assert_eq!(inlines[2], styled("2", |s| s.sup = true));
        assert_eq!(inlines[4], styled("2", |s| s.sub = true));
        assert_eq!(inlines[6], styled("u", |s| s.underline = true));
        assert_eq!(inlines[8], styled("s", |s| s.strike = true));
    }

    #[test]
    fn links_and_images_in_links_know_where_they_go() {
        let blocks = blocks("[a](b.md \"T\") [![i](c.png)](https://d.example)");
        let BlockKind::Paragraph(inlines) = &blocks[0].kind else {
            panic!("{blocks:?}");
        };
        let link = Arc::new(Link {
            href: "b.md".into(),
            title: Some("T".into()),
        });
        assert_eq!(inlines[0], styled("a", |s| s.link = Some(link.clone())));
        let Inline::Image(image) = &inlines[2] else {
            panic!("{inlines:?}");
        };
        assert_eq!(image.link.as_ref().unwrap().href, "https://d.example");
    }

    #[test]
    fn a_picture_has_an_image_for_dark_and_one_for_light() {
        let text = "<picture>\n<source media=\"(prefers-color-scheme: dark)\" srcset=\"d.png 1x, e.png 2x\">\n\
                    <source media=\"(prefers-color-scheme: light)\" srcset=\"l.png\">\n\
                    <img src=\"a.png\" height=\"50%\">\n</picture>\n";
        let blocks = blocks(text);
        let BlockKind::Text(inlines) = &blocks[0].kind else {
            panic!("{blocks:?}");
        };
        let Inline::Image(image) = &inlines[0] else {
            panic!("{inlines:?}");
        };
        assert_eq!(image.dark.as_deref(), Some("d.png"));
        assert_eq!(image.light.as_deref(), Some("l.png"));
        assert_eq!(image.height, Some(Length::Part(0.5)));
    }

    #[test]
    fn scripts_and_styles_do_not_show_and_unknown_tags_show_what_is_in_them() {
        let blocks = blocks(
            "<script>alert(1)</script>\n\n<style>a{}</style>\n\n<foo>bar</foo>\n\n<!-- no -->\n",
        );
        assert_eq!(blocks.len(), 1);
        let (BlockKind::Paragraph(inlines) | BlockKind::Text(inlines)) = &blocks[0].kind else {
            panic!("{blocks:?}");
        };
        assert_eq!(inlines[..], [plain("bar")]);
    }

    #[test]
    fn anchors_give_their_ids_to_the_block_they_are_in() {
        let blocks = blocks("<a name=\"top\"></a>\n\n# A <a id=\"b\"></a>\n");
        assert!(blocks[0].ids.contains(&"top".to_owned()), "{blocks:?}");
        assert!(blocks[0].ids.contains(&"b".to_owned()), "{blocks:?}");
    }

    #[test]
    fn front_matter_is_a_table_or_an_error() {
        let good = blocks("---\na: 1\n---\n");
        assert!(matches!(
            &good[0].kind,
            BlockKind::Table(Table {
                front_matter: true,
                ..
            })
        ));
        let bad = blocks("---\na: [\n---\n");
        assert!(matches!(&bad[0].kind, BlockKind::Error { title, .. }
            if title == "Failed to parse frontmatter"));
    }

    #[test]
    fn elements_nested_without_end_are_read() {
        let deep = "<div>".repeat(2_000) + "x";
        assert_eq!(blocks(&deep).len(), 1);
        let quotes = "> ".repeat(2_000) + "x";
        assert_eq!(blocks(&quotes).len(), 1);
    }
}
