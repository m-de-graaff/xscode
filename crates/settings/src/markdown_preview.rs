//! The settings of the Markdown preview: VS Code 1.150.0's `markdown.preview.*` and
//! `markdown.links.openLocation`, as `extensions/markdown-language-features/package.json`
//! registers them and `src/preview/previewConfig.ts` reads them (MIT, Copyright (c) Microsoft
//! Corporation). `markdown.styles` is not here: the preview is not drawn with CSS.

use markdown::FrontMatter;
use serde_json::Value;

/// The smallest `fontSize` and `lineHeight` that `previewConfig.ts` takes.
const MIN_FONT_SIZE: f64 = 8.0;
const MIN_LINE_HEIGHT: f64 = 0.6;

#[derive(Debug, Clone, PartialEq)]
pub struct MarkdownPreviewOptions {
    /// `breaks`, `linkify`, `typographer` and `frontMatter`: what is in the preview.
    pub render: markdown::Options,
    /// `fontFamily`, as CSS writes it.
    pub font_family: String,
    /// `fontSize`, in pixels.
    pub font_size: f32,
    /// `lineHeight`, in font sizes.
    pub line_height: f32,
    /// `scrollPreviewWithEditor`: the preview shows the lines the editor shows.
    pub scroll_preview_with_editor: bool,
    /// `scrollEditorWithPreview`: and the other way around.
    pub scroll_editor_with_preview: bool,
    /// `markEditorSelection`: a line at the left of the block the cursor is in.
    pub mark_editor_selection: bool,
    /// `doubleClickToSwitchToEditor`
    pub double_click_to_switch_to_editor: bool,
    /// `openMarkdownLinks`: a link to a Markdown file opens in the preview, and not in an editor.
    pub open_links_in_preview: bool,
    /// `markdown.links.openLocation: "beside"`: a link to another file opens at the side.
    pub open_links_beside: bool,
}

impl Default for MarkdownPreviewOptions {
    fn default() -> Self {
        Self {
            render: markdown::Options::default(),
            font_family: "-apple-system, BlinkMacSystemFont, 'Segoe WPC', 'Segoe UI', system-ui, \
                          'Ubuntu', 'Droid Sans', sans-serif"
                .to_owned(),
            font_size: 14.0,
            line_height: 1.6,
            scroll_preview_with_editor: true,
            scroll_editor_with_preview: true,
            mark_editor_selection: false,
            double_click_to_switch_to_editor: false,
            open_links_in_preview: true,
            open_links_beside: false,
        }
    }
}

impl MarkdownPreviewOptions {
    /// Takes one setting. Returns false when it is not one of these.
    pub(crate) fn set(&mut self, name: &str, value: &Value) -> bool {
        if name == "markdown.links.openLocation" {
            match value.as_str() {
                Some("currentGroup") => self.open_links_beside = false,
                Some("beside") => self.open_links_beside = true,
                _ => {}
            }
            return true;
        }
        let Some(key) = name.strip_prefix("markdown.preview.") else {
            return false;
        };
        let flag = |setting: &mut bool| {
            if let Value::Bool(on) = value {
                *setting = *on;
            }
        };
        let number = |setting: &mut f32, min: f64| {
            if let Some(number) = value.as_f64() {
                *setting = number.max(min) as f32;
            }
        };
        match key {
            "breaks" => flag(&mut self.render.breaks),
            "linkify" => flag(&mut self.render.linkify),
            "typographer" => flag(&mut self.render.typographer),
            "frontMatter" => match value.as_str() {
                Some("hide") => self.render.front_matter = FrontMatter::Hide,
                Some("codeBlock") => self.render.front_matter = FrontMatter::CodeBlock,
                Some("table") => self.render.front_matter = FrontMatter::Table,
                _ => {}
            },
            "fontFamily" => {
                if let Some(family) = value.as_str() {
                    self.font_family = family.to_owned();
                }
            }
            "fontSize" => number(&mut self.font_size, MIN_FONT_SIZE),
            "lineHeight" => number(&mut self.line_height, MIN_LINE_HEIGHT),
            "scrollPreviewWithEditor" => flag(&mut self.scroll_preview_with_editor),
            "scrollEditorWithPreview" => flag(&mut self.scroll_editor_with_preview),
            "markEditorSelection" => flag(&mut self.mark_editor_selection),
            "doubleClickToSwitchToEditor" => flag(&mut self.double_click_to_switch_to_editor),
            "openMarkdownLinks" => match value.as_str() {
                Some("inPreview") => self.open_links_in_preview = true,
                Some("inEditor") => self.open_links_in_preview = false,
                _ => {}
            },
            _ => return false,
        }
        true
    }
}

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
