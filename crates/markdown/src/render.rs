#[cfg(test)]
mod tests {
    use super::*;

    fn html(text: &str) -> String {
        render(text, &Options::default())
    }

    fn with(text: &str, set: impl Fn(&mut Options)) -> String {
        let mut options = Options::default();
        set(&mut options);
        render(text, &options)
    }

    // `engine.test.ts`

    #[test]
    fn renders_a_document() {
        assert_eq!(
            html("# hello\n\nworld!"),
            "<h1 data-line=\"0\" class=\"code-line\" dir=\"auto\" id=\"hello\">hello</h1>\n\
             <p data-line=\"2\" class=\"code-line\" dir=\"auto\">world!</p>\n"
        );
    }

    #[test]
    fn renders_all_images() {
        let input = "![](img.png) [](no-img.png) ![](http://example.org/img.png) ![](img.png) \
                     ![](./img2.png)";
        assert_eq!(
            html(input),
            "<p data-line=\"0\" class=\"code-line\" dir=\"auto\">\
             <img src=\"img.png\" alt=\"\" data-src=\"img.png\"> \
             <a href=\"no-img.png\" data-href=\"no-img.png\"></a> \
             <img src=\"http://example.org/img.png\" alt=\"\" data-src=\"http://example.org/img.png\"> \
             <img src=\"img.png\" alt=\"\" data-src=\"img.png\"> \
             <img src=\"./img2.png\" alt=\"\" data-src=\"./img2.png\"></p>\n"
        );
    }

    const FRONT_MATTER: &str = "---\ntitle: Hello\n---\n\n# World";
    const WORLD: &str =
        "<h1 data-line=\"4\" class=\"code-line\" dir=\"auto\" id=\"world\">World</h1>\n";

    #[test]
    fn hides_front_matter() {
        let html = with(FRONT_MATTER, |o| o.front_matter = FrontMatter::Hide);
        assert_eq!(html, WORLD);
    }

    #[test]
    fn renders_front_matter_as_a_code_block() {
        let html = with(FRONT_MATTER, |o| o.front_matter = FrontMatter::CodeBlock);
        assert_eq!(
            html,
            format!(
                "<pre class=\"frontmatter hljs\"><code class=\"language-yaml\">title: Hello</code>\
                 </pre>\n{WORLD}"
            )
        );
    }

    #[test]
    fn renders_front_matter_as_a_table() {
        assert_eq!(
            html(FRONT_MATTER),
            format!(
                "<table class=\"frontmatter\"><tbody><tr><th>title</th><td>Hello</td></tr></tbody>\
                 </table>\n{WORLD}"
            )
        );
    }

    #[test]
    fn shows_an_error_for_front_matter_that_is_not_yaml() {
        let html = html("---\nfoo: [unclosed\n---\n\n# Body");
        assert!(html.contains("<div class=\"frontmatter-error\""), "{html}");
        assert!(html.contains("<h1 data-line=\"4\""), "{html}");
    }

    #[test]
    fn ignores_front_matter_after_the_start_or_without_an_end() {
        for text in [
            "# World\n\n---\ntitle: Hello\n---",
            "---\ntitle: Hello\n\n# World",
        ] {
            assert!(!html(text).contains("frontmatter"), "{text}");
        }
    }

    // Our own.

    #[test]
    fn every_block_has_its_line() {
        let text = "> quote\n\n3. a\n4. b\n\n   c\n\n```rust x\nfn a() {}\n```\n\n---\n\n\
                    | a | b |\n|--:|:-:|\n| 1 | 2 |\n\n<b>raw</b>\n";
        let html = html(text);
        for part in [
            "<blockquote data-line=\"0\"",
            "<ol start=\"3\" data-line=\"2\"",
            "<li data-line=\"3\"",
            "<p data-line=\"5\"",
            "<pre><code data-line=\"7\" class=\"code-line language-rust\" dir=\"auto\">fn a() {}\n</code></pre>",
            "<hr data-line=\"11\"",
            "<table data-line=\"13\"",
            "<th style=\"text-align:right\">a</th><th style=\"text-align:center\">b</th>",
            "<tr data-line=\"15\"",
        ] {
            assert!(html.contains(part), "no {part} in {html}");
        }
    }

    #[test]
    fn a_line_break_is_a_break_with_the_setting() {
        assert!(html("a\nb").contains("a\nb"));
        assert!(with("a\nb", |o| o.breaks = true).contains("a<br>\nb"));
        assert!(html("a  \nb").contains("a<br>\nb"));
    }

    #[test]
    fn urls_and_mail_addresses_are_links_with_the_setting() {
        let link = "<a href=\"https://a.example/x\" data-href=\"https://a.example/x\">\
                    https://a.example/x</a>";
        assert!(html("see https://a.example/x.").contains(&format!("see {link}.")));
        assert!(html("to me@a.example").contains("href=\"mailto:me@a.example\""));
        // Not without a scheme, nor in a link or in code.
        assert!(!html("see a.example/x").contains("<a"));
        assert_eq!(html("[https://a.example/x](y)").matches("<a").count(), 1);
        assert_eq!(
            html("<a href=\"y\">https://b.example</a> z")
                .matches("<a")
                .count(),
            1
        );
        assert!(!html("`https://a.example/x`").contains("<a"));
        assert!(!with("https://a.example/x", |o| o.linkify = false).contains("<a"));
    }

    #[test]
    fn the_typographer_makes_quotes_dashes_and_signs() {
        let text = "\"a\" -- b... (c) +-1";
        assert!(html(text).contains("&quot;a&quot; -- b... (c) +-1"));
        let made = with(text, |o| o.typographer = true);
        assert!(made.contains("“a” – b… © ±1"), "{made}");
    }

    #[test]
    fn one_tilde_is_text_and_two_strike_through() {
        assert!(html("~~a~~").contains("<s>a</s>"));
        assert!(html("~a~").contains("~a~"));
    }

    #[test]
    fn headings_take_their_id_from_their_plain_text() {
        let html = html("# A `b` *c* ![d](e)\n\n# A `b` *c* ![d](e)");
        assert!(html.contains("id=\"a-b-c-d\""), "{html}");
        assert!(html.contains("id=\"a-b-c-d-1\""), "{html}");
    }
}
