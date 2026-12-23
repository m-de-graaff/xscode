use gpui::{
    Bounds, Entity, Modifiers, Pixels, ScrollDelta, ScrollEvent, TestAppContext, VisualTestContext,
    point, px, size,
};

use super::*;

/// A window of 800 by 600 with a preview of this text.
fn show<'a>(
    text: &str,
    cx: &'a mut TestAppContext,
) -> (Entity<MarkdownPreview>, &'a mut VisualTestContext) {
    show_with(text, MarkdownPreviewOptions::default(), cx)
}

fn show_with<'a>(
    text: &str,
    options: MarkdownPreviewOptions,
    cx: &'a mut TestAppContext,
) -> (Entity<MarkdownPreview>, &'a mut VisualTestContext) {
    let blocks = markdown::parse(text, &options.render);
    let (preview, cx) = cx.add_window_view(|_, cx| {
        let mut preview = MarkdownPreview::new(options, &EditorOptions::default(), cx);
        preview.set_blocks(blocks, cx);
        preview
    });
    cx.simulate_resize(size(px(800.0), px(600.0)));
    cx.run_until_parked();
    (preview, cx)
}

fn bounds(cx: &mut VisualTestContext, name: &'static str) -> Bounds<Pixels> {
    cx.debug_bounds(name)
        .unwrap_or_else(|| panic!("no element {name}"))
}

fn top(cx: &mut VisualTestContext, name: &'static str) -> f32 {
    bounds(cx, name).top().as_f32()
}

fn bottom(cx: &mut VisualTestContext, name: &'static str) -> f32 {
    bounds(cx, name).bottom().as_f32()
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() <= 1.0
}

#[gpui::test]
fn blocks_have_the_sizes_and_spaces_of_vs_code(cx: &mut TestAppContext) {
    let (_, cx) = show("# One\n\ntext\n\n## Two\n\nmore\n\n---\n\nend\n", cx);
    // `body { padding: 1em 26px 0 }`
    let heading = bounds(cx, "markdown-h1");
    assert_eq!(heading.origin, point(px(26.0), px(14.0)));
    assert_eq!(heading.size.width, px(800.0 - 52.0));
    // 28 px times 1.25, 0.3em of padding and the line.
    assert!(near(heading.size.height.as_f32(), 35.0 + 8.4 + 1.0));
    // 16 px under a heading and 24 above one.
    let end = bottom(cx, "markdown-h1");
    assert!(near(top(cx, "markdown-text-text"), end + 16.0));
    // A line is 1.6 times 14 px.
    let text = bounds(cx, "markdown-text-text");
    assert!(near(text.size.height.as_f32(), 22.4));
    assert!(near(top(cx, "markdown-h2"), text.bottom().as_f32() + 24.0));
    // The margins of a paragraph and a rule are one.
    let end = bottom(cx, "markdown-text-more");
    assert!(near(top(cx, "markdown-rule"), end + 16.0));
    let end = bottom(cx, "markdown-rule");
    assert!(near(top(cx, "markdown-text-end"), end + 7.0));
}

#[gpui::test]
fn lists_have_markers_beside_their_text(cx: &mut TestAppContext) {
    let (_, cx) = show("9. nine\n10. ten\n    - in\n\n- dot\n", cx);
    let text = bounds(cx, "markdown-text-nine");
    assert_eq!(text.left(), px(26.0 + 40.0));
    let marker = bounds(cx, "markdown-marker-9.");
    assert_eq!((marker.left(), marker.top()), (px(26.0), text.top()));
    assert!(cx.debug_bounds("markdown-marker-10.").is_some());
    // A list in a list: set in further, with an open bullet.
    assert_eq!(bounds(cx, "markdown-text-in").left(), px(26.0 + 80.0));
    assert!(cx.debug_bounds("markdown-marker-◦").is_some());
    assert!(cx.debug_bounds("markdown-marker-•").is_some());
}

#[gpui::test]
fn a_table_is_as_wide_as_its_text_and_not_wider_than_the_page(cx: &mut TestAppContext) {
    let (_, cx) = show("| a | b |\n|---|---|\n| 1 | 2 |\n", cx);
    let table = bounds(cx, "markdown-table");
    assert!(table.size.width < px(100.0), "{table:?}");
    // The text of a column starts at one place.
    assert_eq!(
        bounds(cx, "markdown-text-a").left(),
        bounds(cx, "markdown-text-1").left()
    );

    let long = "word ".repeat(100);
    let (_, cx) = show(&format!("| a | b |\n|---|---|\n| 1 | {long} |\n"), cx);
    let table = bounds(cx, "markdown-table");
    assert!(near(table.size.width.as_f32(), 748.0), "{table:?}");
    // The long text wraps.
    assert!(table.size.height > px(100.0), "{table:?}");
}

#[test]
fn columns_share_what_is_left_by_how_wide_they_want_to_be() {
    let columns = [(10.0, 50.0), (20.0, 220.0)];
    assert_eq!(blocks::column_widths(&columns, 400.0), [50.0, 220.0]);
    assert_eq!(blocks::column_widths(&columns, 150.0), [30.0, 120.0]);
    // Too narrow: the table is wider than the page and scrolls.
    assert_eq!(blocks::column_widths(&columns, 5.0), [10.0, 20.0]);
}

#[gpui::test]
fn centered_text_and_keys_are_words_that_wrap(cx: &mut TestAppContext) {
    let (_, cx) = show("<p align=\"center\"><a href=\"x\">go</a></p>\n", cx);
    let link = bounds(cx, "markdown-link-x");
    let middle = link.center().x.as_f32();
    assert!(near(middle, 400.0), "{link:?}");
}

#[gpui::test]
fn a_click_on_the_summary_opens_details(cx: &mut TestAppContext) {
    let text = "<details>\n<summary>More</summary>\n\nhidden\n\n<details>\n<summary>Two</summary>\n\
                \n\nx\n\n</details>\n</details>\n\n<details>\n<summary>Last</summary>\n\nshown\n\n\
                </details>\n";
    let (preview, cx) = show(text, cx);
    assert!(cx.debug_bounds("markdown-text-hidden").is_none());
    // The number of the last one counts those that do not show.
    let last = bounds(cx, "markdown-summary-2").center();
    cx.simulate_click(last, Modifiers::none());
    cx.run_until_parked();
    assert!(cx.debug_bounds("markdown-text-shown").is_some());
    assert!(cx.debug_bounds("markdown-text-hidden").is_none());

    // They stay open when the text changes.
    let changed = markdown::parse(&text.replace("shown", "other"), &Default::default());
    preview.update(cx, |preview, cx| preview.set_blocks(changed, cx));
    cx.run_until_parked();
    assert!(cx.debug_bounds("markdown-text-other").is_some());
}

#[gpui::test]
fn a_click_on_a_link_asks_the_window_to_open_it(cx: &mut TestAppContext) {
    let (preview, cx) = show("[here](other.md \"T\") and not here", cx);
    let events = Rc::new(RefCell::new(Vec::new()));
    let seen = events.clone();
    cx.update(|_, cx| {
        cx.subscribe(&preview, move |_, event: &PreviewEvent, _| {
            seen.borrow_mut().push(event.clone());
        })
        .detach();
    });
    let text = bounds(cx, "markdown-text-here and not here");
    let link = text.origin + point(px(6.0), px(10.0));
    cx.simulate_mouse_move(link, None, Modifiers::none());
    cx.run_until_parked();
    let hovered = preview.read_with(cx, |preview, _| preview.hovered_link);
    assert_eq!(hovered.map(|(_, link)| link), Some(0));
    cx.simulate_click(link, Modifiers::none());
    let beside = text.origin + point(px(90.0), px(10.0));
    cx.simulate_mouse_move(beside, None, Modifiers::none());
    cx.simulate_click(beside, Modifiers::none());
    assert_eq!(
        *events.borrow(),
        [PreviewEvent::OpenLink("other.md".into())]
    );
    let hovered = preview.read_with(cx, |preview, _| preview.hovered_link);
    assert_eq!(hovered, None);
}

#[gpui::test]
fn the_page_scrolls_with_the_wheel_the_keys_and_the_scrollbar(cx: &mut TestAppContext) {
    let text = (0..200)
        .map(|n| format!("line {n}\n\n"))
        .collect::<String>();
    let (preview, cx) = show(&text, cx);
    let scrolled = |cx: &mut VisualTestContext| {
        cx.run_until_parked();
        preview.read_with(cx, |preview, _| preview.scroll_top())
    };
    assert_eq!(scrolled(cx), 0.0);
    cx.simulate_event(ScrollEvent {
        position: point(px(100.0), px(100.0)),
        delta: ScrollDelta::Pixels(point(px(0.0), px(-100.0))),
        ..Default::default()
    });
    assert_eq!(scrolled(cx), 100.0);
    cx.update(|window, cx| window.focus(&preview.read(cx).focus.clone(), cx));
    cx.simulate_keystrokes("down");
    assert_eq!(scrolled(cx), 140.0);
    cx.simulate_keystrokes("space pagedown");
    assert_eq!(scrolled(cx), 140.0 + 2.0 * 525.0);
    cx.simulate_keystrokes("end");
    let end = scrolled(cx);
    assert!(end > 5000.0, "{end}");
    // `editor.scrollBeyondLastLine`: the last line comes up to the top.
    let last = top(cx, "markdown-text-line 199");
    assert!(near(last, 0.0) || last < 30.0, "{last}");
    cx.simulate_keystrokes("home");
    assert_eq!(scrolled(cx), 0.0);
    let bar = bounds(cx, "markdown-scrollbar");
    cx.simulate_click(bar.center(), Modifiers::none());
    let middle = scrolled(cx);
    assert!(
        near(middle / end, 0.5) && middle > 1000.0,
        "{middle} of {end}"
    );
}

#[gpui::test]
fn front_matter_shows_as_a_table_or_an_error(cx: &mut TestAppContext) {
    let (_, cx) = show("---\ntitle: Hello\n---\n\ntext\n", cx);
    let table = bounds(cx, "markdown-table");
    // `padding: 6px 13px`, with a border.
    let title = bounds(cx, "markdown-text-title");
    assert_eq!(title.left() - table.left(), px(14.0));
    assert_eq!(title.top() - table.top(), px(7.0));
    let (_, cx) = show("---\na: [\n---\n", cx);
    assert!(cx.debug_bounds("markdown-error").is_some());
}

#[test]
fn tabs_are_four_columns_wide() {
    let (text, parts) = code::pieces("\ta\tb\n\tc", &[]);
    assert_eq!(text, "    a   b\n    c");
    assert_eq!(parts, [(text.len(), None)]);
}

#[test]
fn an_image_has_its_own_size_unless_the_html_says_otherwise() {
    let size = |attributes: &str| {
        let blocks = markdown::parse(
            &format!("<img src=\"a.png\" {attributes}>"),
            &Default::default(),
        );
        let (BlockKind::Paragraph(inlines) | BlockKind::Text(inlines)) = &blocks[0].kind else {
            panic!("{blocks:?}");
        };
        let markdown::Inline::Image(image) = &inlines[0] else {
            panic!("{inlines:?}");
        };
        images::shown_size(image, (400.0, 200.0), 300.0)
    };
    // `max-width: 100%`
    assert_eq!(size(""), (300.0, 150.0));
    assert_eq!(size("width=\"100\""), (100.0, 50.0));
    assert_eq!(size("height=\"50\""), (100.0, 50.0));
    assert_eq!(size("width=\"50%\""), (150.0, 75.0));
    assert_eq!(size("width=\"10\" height=\"20\""), (10.0, 20.0));
}

#[gpui::test]
fn images_come_from_the_folder_and_the_web(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().unwrap();
    std::fs::write(folder.path().join("dot.png"), crate::pictures::tests::dot()).unwrap();
    cx.update(|cx| {
        cx.set_http_client(gpui::http_client::FakeHttpClient::create(
            |request| async move {
                let svg = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"90\" height=\"20\"/>";
                let status = if request.uri().path() == "/badge" {
                    200
                } else {
                    404
                };
                Ok(gpui::http_client::Response::builder()
                    .status(status)
                    .body(svg.to_owned().into())?)
            },
        ));
    });
    let text = "<img src=\"dot.png\" width=\"50\">\n\n![b](https://example.com/badge) \
                ![gone](https://example.com/gone) ![no](http://example.com/badge)\n\nend\n";
    let (preview, cx) = show(text, cx);
    // The document is not saved: the file is not known yet.
    assert!(cx.debug_bounds("markdown-broken-dot.png").is_some());
    preview.update(cx, |preview, cx| {
        preview.set_document(Some(folder.path().join("a.md")), None, cx);
    });
    cx.executor().allow_parking();
    cx.run_until_parked();
    let dot = bounds(cx, "markdown-image-dot.png");
    assert_eq!(dot.size, size(px(50.0), px(50.0)));
    let badge = bounds(cx, "markdown-image-https://example.com/badge");
    assert_eq!(badge.size, size(px(90.0), px(20.0)));
    assert!(
        cx.debug_bounds("markdown-broken-https://example.com/gone")
            .is_some()
    );
    assert!(
        cx.debug_bounds("markdown-broken-http://example.com/badge")
            .is_some()
    );
    // The text below moved down.
    assert!(top(cx, "markdown-text-end") > badge.bottom().as_f32());
}

#[gpui::test]
fn an_image_in_a_link_opens_the_link(cx: &mut TestAppContext) {
    let (preview, cx) = show("[![b](a.png)](other.md)\n", cx);
    let events = Rc::new(RefCell::new(Vec::new()));
    let seen = events.clone();
    cx.update(|_, cx| {
        cx.subscribe(&preview, move |_, event: &PreviewEvent, _| {
            seen.borrow_mut().push(event.clone());
        })
        .detach();
    });
    let link = bounds(cx, "markdown-link-other.md").center();
    cx.simulate_click(link, Modifiers::none());
    assert_eq!(
        *events.borrow(),
        [PreviewEvent::OpenLink("other.md".into())]
    );
}

#[gpui::test]
fn code_has_the_colors_of_its_language(cx: &mut TestAppContext) {
    let (preview, cx) = show("```rs\nlet é = \"b\";\n```\n\n```\nlet\n```\n", cx);
    cx.run_until_parked();
    preview.read_with(cx, |preview, _| {
        assert_eq!(preview.code.spans.len(), 1);
        let ((_, text), spans) = preview.code.spans.iter().next().unwrap();
        let (_, parts) = code::pieces(text, spans);
        let lens: Vec<_> = parts
            .iter()
            .map(|(len, scope)| (*len, scope.is_some()))
            .collect();
        // `let`, the space, `é` which is two bytes long.
        assert_eq!(lens[..3], [(3, true), (1, false), (2, true)]);
        assert_eq!(lens.iter().map(|(len, _)| len).sum::<usize>(), text.len());
    });
}

#[gpui::test]
fn the_button_in_a_code_block_copies_it(cx: &mut TestAppContext) {
    let (preview, cx) = show("```\na\n\tb\n```\n", cx);
    let button = bounds(cx, "markdown-copy");
    let code = bounds(cx, "markdown-code");
    assert_eq!(button.right(), code.right() - px(9.0));
    assert_eq!(button.size, size(px(28.0), px(28.0)));
    // It shows while the mouse is on the block, and only then takes a click.
    cx.simulate_mouse_move(button.center(), None, Modifiers::none());
    cx.simulate_click(button.center(), Modifiers::none());
    let copied = cx.read_from_clipboard().and_then(|item| item.text());
    assert_eq!(copied.as_deref(), Some("a\n\tb\n"));
    let shows = |cx: &mut VisualTestContext| {
        preview.read_with(cx, |preview, _| preview.code.copied.is_some())
    };
    assert!(shows(cx));
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(2));
    cx.run_until_parked();
    assert!(!shows(cx));
}
