//! The editor's font: which installed family is used, and how wide its characters are. Follows
//! VS Code 1.150.0's `src/vs/editor/browser/config/fontMeasurements.ts`.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use editor::{CharWidths, FontOptions};
use gpui::{
    Font, FontFallbacks, FontFeatures, FontStyle, FontWeight, Pixels, SharedString,
    StrikethroughStyle, TextRun, UnderlineStyle, Window, px, rgba,
};

use crate::active_theme::TokenStyle;

#[derive(Clone)]
pub struct EditorFont {
    pub font: Font,
    pub size: Pixels,
    pub line_height: f32,
    /// The width of the widest digit.
    pub digit_width: f32,
    /// The width of a typical character.
    pub char_width: f32,
    /// The width of a typical full-width character, from whichever font has it.
    pub full_width_char_width: f32,
}

impl EditorFont {
    pub fn resolve(options: &FontOptions, window: &Window) -> Self {
        let text_system = window.text_system();
        let (family, fallbacks) = pick_families(
            &options.families(),
            &text_system.all_font_names(),
            "Consolas",
        );
        let ligatures = u32::from(options.ligatures);
        let font = Font {
            family: family.into(),
            features: FontFeatures(Arc::new(vec![
                ("liga".into(), ligatures),
                ("calt".into(), ligatures),
            ])),
            fallbacks: Some(FontFallbacks::from_fonts(fallbacks)),
            weight: FontWeight(options.weight_value()),
            style: FontStyle::Normal,
        };
        let size = px(options.size_px());
        let id = text_system.resolve_font(&font);
        let width = |c| text_system.layout_width(id, size, c).as_f32();
        let (digit_width, char_width) = (('0'..='9').map(width).fold(0.0, f32::max), width('n'));
        // VS Code measures a full-width `m` with the fallbacks too.
        let full_width = SharedString::new_static("\u{ff4d}");
        let run = TextRun {
            len: full_width.len(),
            font: font.clone(),
            color: rgba(0).into(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let full_width_char_width = text_system
            .shape_line(full_width, size, &[run], None)
            .width()
            .as_f32();
        Self {
            digit_width,
            char_width,
            full_width_char_width: if full_width_char_width > 2.0 {
                full_width_char_width
            } else {
                char_width * 2.0
            },
            line_height: options.line_height_px(),
            font,
            size,
        }
    }

    /// How many columns wide each char is drawn in this font, for `editor.wrappingStrategy`
    /// `advanced`: its advance over that of `n`, measured once per char.
    pub fn char_widths(&self, window: &Window) -> CharWidths {
        let text_system = window.text_system().clone();
        let (id, size, column) = (
            text_system.resolve_font(&self.font),
            self.size,
            self.char_width,
        );
        let measured = RefCell::new(HashMap::new());
        let measure = move |c: char| {
            *measured.borrow_mut().entry(c).or_insert_with(|| {
                f64::from(text_system.layout_width(id, size, c).as_f32() / column)
            })
        };
        CharWidths {
            key: format!("{:?} {:?} {}", self.font, self.size, self.char_width),
            measure: Rc::new(measure),
        }
    }

    /// The style for `len` bytes of text in a 0xRRGGBBAA colour.
    pub fn run(&self, len: usize, color: u32) -> TextRun {
        TextRun {
            len,
            font: self.font.clone(),
            color: rgba(color).into(),
            background_color: None,
            underline: None,
            strikethrough: None,
        }
    }

    /// `len` bytes of text in the style of its part of the text.
    pub fn styled_run(&self, len: usize, style: TokenStyle) -> TextRun {
        styled_run(&self.font, len, style)
    }
}

/// A run of text in a font, with the look of a token.
pub fn styled_run(font: &Font, len: usize, style: TokenStyle) -> TextRun {
    let mut font = font.clone();
    if style.bold {
        font.weight = FontWeight::BOLD;
    }
    if style.italic {
        font.style = FontStyle::Italic;
    }
    let line = px(1.0);
    TextRun {
        len,
        font,
        color: rgba(style.color).into(),
        background_color: None,
        underline: style.underline.then_some(UnderlineStyle {
            thickness: line,
            color: None,
            wavy: false,
        }),
        strikethrough: style.strikethrough.then_some(StrikethroughStyle {
            thickness: line,
            color: None,
        }),
    }
}

/// The first wanted family that is installed, and the other installed ones as fallbacks. GPUI
/// would replace a missing family with a proportional font. `last` is for when none of them is.
/// `installed` can be empty, when the text system has no list.
pub(crate) fn pick_families(
    wanted: &[String],
    installed: &[String],
    last: &str,
) -> (String, Vec<String>) {
    let mut families: Vec<String> = if installed.is_empty() {
        wanted.to_vec()
    } else {
        wanted
            .iter()
            .filter_map(|name| installed.iter().find(|i| i.eq_ignore_ascii_case(name)))
            .cloned()
            .collect()
    };
    if families.is_empty() {
        families.push(last.to_owned());
    }
    let first = families.remove(0);
    (first, families)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| name.to_string()).collect()
    }

    #[test]
    fn the_first_installed_family_is_used() {
        let wanted = names(&["Fira Code", "consolas", "Courier New"]);
        let installed = names(&["Arial", "Consolas", "Courier New"]);
        assert_eq!(
            pick_families(&wanted, &installed, "Consolas"),
            ("Consolas".to_owned(), names(&["Courier New"]))
        );
    }

    #[test]
    fn without_a_font_list_the_wanted_families_are_tried() {
        let wanted = names(&["Fira Code", "Consolas"]);
        assert_eq!(
            pick_families(&wanted, &[], "Consolas"),
            ("Fira Code".to_owned(), names(&["Consolas"]))
        );
    }
}
