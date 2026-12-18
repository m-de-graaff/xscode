//! A color as themes write it.

/// 0xRRGGBBAA.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Color(pub u32);

impl Color {
    pub const TRANSPARENT: Color = Color(0);

    /// `#rgb`, `#rgba`, `#rrggbb` or `#rrggbbaa`, as VS Code's `Color.fromHex` reads them.
    pub fn parse(text: &str) -> Option<Color> {
        let hex = text.strip_prefix('#')?;
        if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let digits: Vec<u32> = hex.chars().filter_map(|c| c.to_digit(16)).collect();
        let value = match digits.len() {
            3 | 4 => {
                let alpha = digits.get(3).copied().unwrap_or(15);
                [digits[0], digits[1], digits[2], alpha]
                    .iter()
                    .fold(0, |value, digit| (value << 8) | (digit * 17))
            }
            6 => (u32::from_str_radix(hex, 16).ok()? << 8) | 0xff,
            8 => u32::from_str_radix(hex, 16).ok()?,
            _ => return None,
        };
        Some(Color(value))
    }

    /// The same color, `factor` times as opaque: VS Code's `transparent`.
    pub fn transparent(self, factor: f32) -> Color {
        let alpha = (self.0 & 0xff) as f32 * factor;
        Color((self.0 & 0xffff_ff00) | alpha.round().clamp(0.0, 255.0) as u32)
    }

    pub fn alpha(self) -> u8 {
        (self.0 & 0xff) as u8
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_forms_of_hex_are_read() {
        assert_eq!(Color::parse("#ABC"), Some(Color(0xaabbccff)));
        assert_eq!(Color::parse("#abc8"), Some(Color(0xaabbcc88)));
        assert_eq!(Color::parse("#276782"), Some(Color(0x276782ff)));
        assert_eq!(Color::parse("#276782dd"), Some(Color(0x276782dd)));
        for bad in ["276782", "#27678", "#2767822", "#gggggg", "", "#"] {
            assert_eq!(Color::parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn transparent_scales_the_alpha() {
        assert_eq!(Color(0x3c3c3cff).transparent(0.6), Color(0x3c3c3c99));
        assert_eq!(Color(0x79797966).transparent(0.5), Color(0x79797933));
    }
}
