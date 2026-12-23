#[cfg(test)]
mod tests {
    use super::*;
    use crate::Settings;

    #[test]
    fn the_defaults_are_those_of_vs_code() {
        let options = Settings::default().markdown_preview;
        assert!(!options.render.breaks && options.render.linkify && !options.render.typographer);
        assert_eq!(options.render.front_matter, FrontMatter::Table);
        assert_eq!((options.font_size, options.line_height), (14.0, 1.6));
        assert!(options.font_family.contains("'Segoe UI'"));
        assert!(options.scroll_preview_with_editor && options.scroll_editor_with_preview);
        assert!(!options.mark_editor_selection && !options.double_click_to_switch_to_editor);
        assert!(options.open_links_in_preview && !options.open_links_beside);
    }

    #[test]
    fn every_setting_is_read() {
        let text = r#"{
            "markdown.preview.breaks": true,
            "markdown.preview.linkify": false,
            "markdown.preview.typographer": true,
            "markdown.preview.frontMatter": "codeBlock",
            "markdown.preview.fontFamily": "Georgia",
            "markdown.preview.fontSize": 18,
            "markdown.preview.lineHeight": 2,
            "markdown.preview.scrollPreviewWithEditor": false,
            "markdown.preview.scrollEditorWithPreview": false,
            "markdown.preview.markEditorSelection": true,
            "markdown.preview.doubleClickToSwitchToEditor": true,
            "markdown.preview.openMarkdownLinks": "inEditor",
            "markdown.links.openLocation": "beside"
        }"#;
        assert_eq!(
            Settings::parse(text).unwrap().markdown_preview,
            MarkdownPreviewOptions {
                render: markdown::Options {
                    breaks: true,
                    linkify: false,
                    typographer: true,
                    front_matter: FrontMatter::CodeBlock,
                },
                font_family: "Georgia".to_owned(),
                font_size: 18.0,
                line_height: 2.0,
                scroll_preview_with_editor: false,
                scroll_editor_with_preview: false,
                mark_editor_selection: true,
                double_click_to_switch_to_editor: true,
                open_links_in_preview: false,
                open_links_beside: true,
            }
        );
    }

    #[test]
    fn small_numbers_are_the_smallest_and_other_values_keep_the_defaults() {
        let text = r#"{
            "markdown.preview.fontSize": 2,
            "markdown.preview.lineHeight": 0.1,
            "markdown.preview.breaks": "yes",
            "markdown.preview.frontMatter": "other",
            "markdown.links.openLocation": 3
        }"#;
        assert_eq!(
            Settings::parse(text).unwrap().markdown_preview,
            MarkdownPreviewOptions {
                font_size: 8.0,
                line_height: 0.6,
                ..MarkdownPreviewOptions::default()
            }
        );
    }
}
