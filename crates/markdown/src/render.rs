//! Markdown as HTML: `MarkdownItEngine.render` of VS Code 1.150.0's
//! `extensions/markdown-language-features/src/markdownEngine.ts` (MIT, Copyright (c) Microsoft
//! Corporation), with `pulldown-cmark` in place of `markdown-it`. Every block has the line it
//! starts on (`pluginSourceMap`), every heading an id, and raw HTML goes through as it is.

use linkify::{LinkFinder, LinkKind};
use pulldown_cmark::{
    Alignment, CodeBlockKind, CowStr, Event, LinkType, Options as Extensions, Parser, Tag, TagEnd,
};

use crate::slug::SlugBuilder;
use crate::{FrontMatter, Options, front_matter};

/// `escapeHtml`
pub(crate) fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(c),
        }
    }
    out
}

/// The HTML of a Markdown document.
pub fn render(text: &str, options: &Options) -> String {
    let mut out = String::with_capacity(text.len() * 3 / 2);
    let start = match front_matter::split(text) {
        Some((content, end)) => {
            match options.front_matter {
                FrontMatter::Hide => {}
                FrontMatter::CodeBlock => out.push_str(&format!(
                    "<pre class=\"frontmatter hljs\"><code class=\"language-yaml\">{}</code></pre>\n",
                    escape(content)
                )),
                FrontMatter::Table => out.push_str(&front_matter::table(content)),
            }
            end
        }
        None => 0,
    };
    let mut extensions = Extensions::ENABLE_TABLES | Extensions::ENABLE_STRIKETHROUGH;
    if options.typographer {
        extensions |= Extensions::ENABLE_SMART_PUNCTUATION;
    }
    let body = &text[start..];
    let mut writer = Writer {
        body,
        start,
        options,
        // The line starts, for the line of an offset.
        lines: std::iter::once(0)
            .chain(text.match_indices('\n').map(|(at, _)| at + 1))
            .collect(),
        slugs: SlugBuilder::default(),
        heading: None,
        links: 0,
        images: Vec::new(),
        aligns: Vec::new(),
        column: 0,
        in_head: false,
        code: false,
        strikes: Vec::new(),
        out,
    };
    let mut texts = Vec::new();
    for (event, range) in Parser::new_ext(body, extensions).into_offset_iter() {
        if let Event::Text(text) = event {
            texts.push((text, range));
            continue;
        }
        writer.texts(&mut texts);
        writer.event(event, range);
    }
    writer.texts(&mut texts);
    writer.out
}

/// The addresses in a text, with what is around them.
fn spans(text: &str) -> impl Iterator<Item = (&str, Option<String>)> {
    LinkFinder::new().spans(text).map(|span| {
        let shown = span.as_str();
        let href = match span.kind() {
            Some(LinkKind::Email) => Some(format!("mailto:{shown}")),
            // The schemes of `linkify-it`; without one it is no link (`fuzzyLink: false`).
            Some(LinkKind::Url) => {
                let lower = shown.to_ascii_lowercase();
                ["http://", "https://", "ftp://"]
                    .iter()
                    .any(|scheme| lower.starts_with(scheme))
                    .then(|| shown.to_owned())
            }
            _ => None,
        };
        (shown, href)
    })
}

struct Writer<'a> {
    body: &'a str,
    start: usize,
    options: &'a Options,
    lines: Vec<usize>,
    slugs: SlugBuilder,
    /// A heading being written: where it starts in the output, its line, and its plain text.
    heading: Option<(usize, usize, String)>,
    /// How many links the text is in, Markdown's and HTML's.
    links: usize,
    /// The images being written, whose text is their `alt`: `src`, title and `alt`.
    images: Vec<(String, String, String)>,
    aligns: Vec<Alignment>,
    column: usize,
    in_head: bool,
    /// In a code block.
    code: bool,
    /// The strikethroughs the text is in: whether each has two tildes.
    strikes: Vec<bool>,
    out: String,
}

impl Writer<'_> {
    fn line(&self, at: usize) -> usize {
        let at = self.start + at;
        self.lines.partition_point(|start| *start <= at) - 1
    }

    /// The attributes `pluginSourceMap` gives a block.
    fn source(&self, at: usize) -> String {
        let line = self.line(at);
        format!(" data-line=\"{line}\" class=\"code-line\" dir=\"auto\"")
    }

    fn open(&mut self, tag: &str, at: usize) {
        let source = self.source(at);
        self.out.push_str(&format!("<{tag}{source}>"));
    }

    /// Texts that follow each other. An address in them stays as it is written: the typographer
    /// changes what is around it.
    fn texts(&mut self, texts: &mut Vec<(CowStr, std::ops::Range<usize>)>) {
        let Some(start) = texts.first().map(|(_, range)| range.start) else {
            return;
        };
        let texts = std::mem::take(texts);
        let plain = self.code || !self.images.is_empty();
        if plain || !self.options.typographer || !self.options.linkify || self.links > 0 {
            let text: String = texts.iter().map(|(text, _)| &**text).collect();
            self.event(Event::Text(text.into()), start..start);
            return;
        }
        // The text as it is written, and where in it the typographer made something else.
        let mut written = String::new();
        let mut made = Vec::new();
        for (text, range) in &texts {
            let source = &self.body[range.clone()];
            let sign = !source.is_empty()
                && source
                    .bytes()
                    .all(|c| matches!(c, b'-' | b'.' | b'\'' | b'"'));
            if sign && source != &**text {
                made.push((written.len()..written.len() + source.len(), &**text));
                written.push_str(source);
            } else {
                written.push_str(text);
            }
        }
        let mut at = 0;
        for (span, href) in spans(&written) {
            let end = at + span.len();
            if let Some(href) = href {
                self.write_link(&href, span);
            } else {
                let mut text = String::new();
                let mut from = at;
                for (range, sign) in &made {
                    if range.start >= from && range.end <= end {
                        text.push_str(&written[from..range.start]);
                        text.push_str(sign);
                        from = range.end;
                    }
                }
                text.push_str(&written[from..end]);
                self.write_plain(&signs(&text));
            }
            at = end;
        }
    }

    /// Text that is no address.
    fn write_plain(&mut self, text: &str) {
        if let Some((_, _, plain)) = &mut self.heading {
            plain.push_str(text);
        }
        self.out.push_str(&escape(text));
    }

    fn write_link(&mut self, href: &str, shown: &str) {
        let href = escape(href);
        self.out
            .push_str(&format!("<a href=\"{href}\" data-href=\"{href}\">"));
        self.write_plain(shown);
        self.out.push_str("</a>");
    }

    fn event(&mut self, event: Event, range: std::ops::Range<usize>) {
        let at = range.start;
        // The text of an image is its `alt`.
        if let Some((_, _, alt)) = self.images.last_mut() {
            match &event {
                Event::Text(text) | Event::Code(text) => {
                    alt.push_str(text);
                    if let Some((_, _, plain)) = &mut self.heading {
                        plain.push_str(text);
                    }
                    return;
                }
                Event::SoftBreak | Event::HardBreak => {
                    alt.push('\n');
                    return;
                }
                Event::Start(Tag::Image { .. }) | Event::End(TagEnd::Image) => {}
                _ => return,
            }
        }
        match event {
            Event::Start(tag) => self.start_tag(tag, at),
            Event::End(tag) => self.end_tag(tag),
            Event::Text(text) => self.write_text(&text),
            Event::Code(text) => {
                if let Some((_, _, plain)) = &mut self.heading {
                    plain.push_str(&text);
                }
                self.out
                    .push_str(&format!("<code>{}</code>", escape(&text)));
            }
            Event::Html(html) => self.out.push_str(&html),
            Event::InlineHtml(html) => {
                let lower = html.to_ascii_lowercase();
                if lower.starts_with("<a ") || lower == "<a>" {
                    self.links += 1;
                } else if lower.starts_with("</a") {
                    self.links = self.links.saturating_sub(1);
                }
                self.out.push_str(&html);
            }
            Event::SoftBreak if self.options.breaks => self.out.push_str("<br>\n"),
            Event::SoftBreak => self.out.push('\n'),
            Event::HardBreak => self.out.push_str("<br>\n"),
            Event::Rule => {
                self.open("hr", at);
                self.out.push('\n');
            }
            // Not turned on: GitHub's, which VS Code's preview does not have either.
            Event::InlineMath(_)
            | Event::DisplayMath(_)
            | Event::FootnoteReference(_)
            | Event::TaskListMarker(_) => {}
        }
    }

    fn start_tag(&mut self, tag: Tag, at: usize) {
        match tag {
            Tag::Paragraph => self.open("p", at),
            Tag::Heading { .. } => {
                self.heading = Some((self.out.len(), self.line(at), String::new()));
            }
            Tag::BlockQuote(_) => {
                self.open("blockquote", at);
                self.out.push('\n');
            }
            Tag::CodeBlock(kind) => {
                let language = match &kind {
                    CodeBlockKind::Fenced(info) => info.split_whitespace().next().unwrap_or(""),
                    CodeBlockKind::Indented => "",
                };
                let class = if language.is_empty() {
                    "code-line".to_owned()
                } else {
                    format!("code-line language-{}", escape(language))
                };
                let line = self.line(at);
                self.code = true;
                self.out.push_str(&format!(
                    "<pre><code data-line=\"{line}\" class=\"{class}\" dir=\"auto\">"
                ));
            }
            // A marker for its line, as VS Code's `html_block` renderer.
            Tag::HtmlBlock => {
                let source = self.source(at);
                self.out.push_str(&format!("<div{source}></div>\n"));
            }
            Tag::List(None | Some(1)) => {
                self.open(
                    if matches!(tag, Tag::List(None)) {
                        "ul"
                    } else {
                        "ol"
                    },
                    at,
                );
                self.out.push('\n');
            }
            Tag::List(Some(first)) => {
                let source = self.source(at);
                self.out
                    .push_str(&format!("<ol start=\"{first}\"{source}>\n"));
            }
            Tag::Item => self.open("li", at),
            Tag::Table(aligns) => {
                self.aligns = aligns;
                self.open("table", at);
                self.out.push('\n');
            }
            Tag::TableHead => {
                self.in_head = true;
                self.column = 0;
                self.open("thead", at);
                self.open("tr", at);
            }
            Tag::TableRow => {
                self.column = 0;
                self.open("tr", at);
            }
            Tag::TableCell => {
                let tag = if self.in_head { "th" } else { "td" };
                let align = match self.aligns.get(self.column) {
                    Some(Alignment::Left) => " style=\"text-align:left\"",
                    Some(Alignment::Center) => " style=\"text-align:center\"",
                    Some(Alignment::Right) => " style=\"text-align:right\"",
                    _ => "",
                };
                self.column += 1;
                self.out.push_str(&format!("<{tag}{align}>"));
            }
            Tag::Emphasis => self.out.push_str("<em>"),
            Tag::Strong => self.out.push_str("<strong>"),
            Tag::Strikethrough => {
                // `markdown-it` takes two tildes only.
                let double = self.body[at..].starts_with("~~");
                self.strikes.push(double);
                self.out.push_str(if double { "<s>" } else { "~" });
            }
            Tag::Link {
                link_type,
                dest_url,
                title,
                ..
            } => {
                self.links += 1;
                let href = match link_type {
                    LinkType::Email => format!("mailto:{dest_url}"),
                    _ => dest_url.to_string(),
                };
                let href = escape(&href);
                let title = if title.is_empty() {
                    String::new()
                } else {
                    format!(" title=\"{}\"", escape(&title))
                };
                self.out
                    .push_str(&format!("<a href=\"{href}\"{title} data-href=\"{href}\">"));
            }
            Tag::Image {
                dest_url, title, ..
            } => self
                .images
                .push((dest_url.to_string(), title.to_string(), String::new())),
            // Not turned on.
            Tag::FootnoteDefinition(_)
            | Tag::DefinitionList
            | Tag::DefinitionListTitle
            | Tag::DefinitionListDefinition
            | Tag::Superscript
            | Tag::Subscript
            | Tag::MetadataBlock(_) => {}
        }
    }

    fn end_tag(&mut self, tag: TagEnd) {
        match tag {
            TagEnd::Paragraph => self.out.push_str("</p>\n"),
            TagEnd::Heading(level) => {
                let Some((start, line, plain)) = self.heading.take() else {
                    return;
                };
                let level = level as usize;
                let id = self.slugs.add(&plain);
                let open = format!(
                    "<h{level} data-line=\"{line}\" class=\"code-line\" dir=\"auto\" id=\"{}\">",
                    escape(&id)
                );
                self.out.insert_str(start, &open);
                self.out.push_str(&format!("</h{level}>\n"));
            }
            TagEnd::BlockQuote(_) => self.out.push_str("</blockquote>\n"),
            TagEnd::CodeBlock => {
                self.code = false;
                self.out.push_str("</code></pre>\n");
            }
            TagEnd::List(ordered) => {
                self.out
                    .push_str(if ordered { "</ol>\n" } else { "</ul>\n" });
            }
            TagEnd::Item => self.out.push_str("</li>\n"),
            TagEnd::Table => self.out.push_str("</tbody></table>\n"),
            TagEnd::TableHead => {
                self.in_head = false;
                self.out.push_str("</tr></thead>\n<tbody>");
            }
            TagEnd::TableRow => self.out.push_str("</tr>\n"),
            TagEnd::TableCell => {
                self.out
                    .push_str(if self.in_head { "</th>" } else { "</td>" });
            }
            TagEnd::Emphasis => self.out.push_str("</em>"),
            TagEnd::Strong => self.out.push_str("</strong>"),
            TagEnd::Strikethrough => {
                let double = self.strikes.pop().unwrap_or(false);
                self.out.push_str(if double { "</s>" } else { "~" });
            }
            TagEnd::Link => {
                self.links = self.links.saturating_sub(1);
                self.out.push_str("</a>");
            }
            TagEnd::Image => {
                let Some((src, title, alt)) = self.images.pop() else {
                    return;
                };
                if let Some((_, _, outer)) = self.images.last_mut() {
                    outer.push_str(&alt);
                    return;
                }
                let src = escape(&src);
                let title = if title.is_empty() {
                    String::new()
                } else {
                    format!(" title=\"{}\"", escape(&title))
                };
                self.out.push_str(&format!(
                    "<img src=\"{src}\" alt=\"{}\"{title} data-src=\"{src}\">",
                    escape(&alt)
                ));
            }
            TagEnd::HtmlBlock
            | TagEnd::FootnoteDefinition
            | TagEnd::DefinitionList
            | TagEnd::DefinitionListTitle
            | TagEnd::DefinitionListDefinition
            | TagEnd::Superscript
            | TagEnd::Subscript
            | TagEnd::MetadataBlock(_) => {}
        }
    }

    fn write_text(&mut self, text: &str) {
        if self.code {
            self.out.push_str(&escape(text));
            return;
        }
        let replaced;
        let text = if self.options.typographer {
            replaced = signs(text);
            &replaced
        } else {
            text
        };
        if !self.options.linkify || self.links > 0 {
            self.write_plain(text);
            return;
        }
        for (shown, href) in spans(text) {
            match href {
                Some(href) => self.write_link(&href, shown),
                None => self.write_plain(shown),
            }
        }
    }
}

/// The signs `markdown-it`'s typographer makes besides quotes, dashes and dots.
fn signs(text: &str) -> String {
    let mut out = text.to_owned();
    for (from, to) in [
        ("(c)", "©"),
        ("(C)", "©"),
        ("(r)", "®"),
        ("(R)", "®"),
        ("(tm)", "™"),
        ("(TM)", "™"),
        ("+-", "±"),
    ] {
        out = out.replace(from, to);
    }
    out
}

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

    #[test]
    fn the_typographer_leaves_addresses_as_they_are() {
        let made = with(
            "\"x\" -- https://a.example/a--b(c)...d -- (c) me--you@a.example",
            |o| o.typographer = true,
        );
        let link = "https://a.example/a--b(c)...d";
        assert!(
            made.contains(&format!(
                "“x” – <a href=\"{link}\" data-href=\"{link}\">{link}</a> – ©"
            )),
            "{made}"
        );
        assert!(made.contains("mailto:me--you@a.example"), "{made}");
        // What is escaped or written as an entity is no quote or dash of the typographer.
        let made = with("&mdash; \\\"a\\\" https://a.example/x&amp;y", |o| {
            o.typographer = true;
        });
        assert!(
            made.contains("— &quot;a&quot; <a href=\"https://a.example/x&amp;y\""),
            "{made}"
        );
    }
}
