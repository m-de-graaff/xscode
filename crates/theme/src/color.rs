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

    fn channels(self) -> [f64; 4] {
        let [r, g, b, a] = self.0.to_be_bytes();
        [
            f64::from(r),
            f64::from(g),
            f64::from(b),
            f64::from(a) / 255.0,
        ]
    }

    /// Over an opaque background, the opaque color that looks the same: VS Code's `makeOpaque`,
    /// which drops the fractions (`RGBA`'s `| 0`). An opaque color, or one over a background that
    /// is not opaque, stays as it is.
    pub fn make_opaque(self, background: Color) -> Color {
        if self.alpha() == 0xff || background.alpha() != 0xff {
            return self;
        }
        let [r, g, b, a] = self.channels();
        let [br, bg, bb, _] = background.channels();
        let mix = |back: f64, own: f64| (back - a * (back - own)).clamp(0.0, 255.0) as u32;
        Color(mix(br, r) << 24 | mix(bg, g) << 16 | mix(bb, b) << 8 | 0xff)
    }

    /// The color with its lightness `factor` lower, through HSL as VS Code's `darken` does,
    /// with the same rounding.
    pub fn darken(self, factor: f64) -> Color {
        let [r, g, b, _] = self.channels();
        let (h, s, l) = to_hsl(r / 255.0, g / 255.0, b / 255.0);
        let l = round3((l - l * factor).clamp(0.0, 1.0));
        let [r, g, b] = from_hsl(h, s, l);
        Color(r << 24 | g << 16 | b << 8 | self.0 & 0xff)
    }
}

impl Color {
    /// VS Code's `Color.lighten`: the lightness made `factor` times greater.
    pub fn lighten(self, factor: f64) -> Color {
        let [r, g, b, _] = self.channels();
        let (h, s, l) = to_hsl(r / 255.0, g / 255.0, b / 255.0);
        let l = round3((l + l * factor).clamp(0.0, 1.0));
        let [r, g, b] = from_hsl(h, s, l);
        Color(r << 24 | g << 16 | b << 8 | self.0 & 0xff)
    }
}

fn round3(value: f64) -> f64 {
    (value * 1000.0).round() / 1000.0
}

/// Hue in whole degrees, saturation and lightness to three decimals: `HSLA.fromRGBA`.
fn to_hsl(r: f64, g: f64, b: f64) -> (f64, f64, f64) {
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (min + max) / 2.0;
    let chroma = max - min;
    let (mut h, mut s) = (0.0, 0.0);
    if chroma > 0.0 {
        s = if l <= 0.5 {
            chroma / (2.0 * l)
        } else {
            chroma / (2.0 - 2.0 * l)
        }
        .min(1.0);
        h = if max == r {
            (g - b) / chroma + if g < b { 6.0 } else { 0.0 }
        } else if max == g {
            (b - r) / chroma + 2.0
        } else {
            (r - g) / chroma + 4.0
        };
        h = (h * 60.0).round();
    }
    (
        h.clamp(0.0, 360.0).trunc(),
        round3(s.clamp(0.0, 1.0)),
        round3(l),
    )
}

/// `HSLA.toRGBA`.
fn from_hsl(h: f64, s: f64, l: f64) -> [u32; 3] {
    let h = h / 360.0;
    let (r, g, b) = if s == 0.0 {
        (l, l, l)
    } else {
        let q = if l < 0.5 {
            l * (1.0 + s)
        } else {
            l + s - l * s
        };
        let p = 2.0 * l - q;
        (
            hue_to_rgb(p, q, h + 1.0 / 3.0),
            hue_to_rgb(p, q, h),
            hue_to_rgb(p, q, h - 1.0 / 3.0),
        )
    };
    [r, g, b].map(|channel| (channel * 255.0).round().clamp(0.0, 255.0) as u32)
}

fn hue_to_rgb(p: f64, q: f64, mut t: f64) -> f64 {
    if t < 0.0 {
        t += 1.0;
    }
    if t > 1.0 {
        t -= 1.0;
    }
    if t < 1.0 / 6.0 {
        p + (q - p) * 6.0 * t
    } else if t < 0.5 {
        q
    } else if t < 2.0 / 3.0 {
        p + (q - p) * (2.0 / 3.0 - t) * 6.0
    } else {
        p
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
    fn a_transparent_color_over_a_background_becomes_opaque() {
        // `foreground` at 15 % over Dark Modern's side bar, as VS Code makes `surface.border`.
        // VS Code's alpha is 0.15, this one 38 / 255: VS Code gets 0x33 for each channel.
        let border = Color(0xcccccc26).make_opaque(Color(0x181818ff));
        assert_eq!(border, Color(0x323232ff));
        assert_eq!(
            Color(0x112233ff).make_opaque(Color(0xffffffff)),
            Color(0x112233ff)
        );
        assert_eq!(
            Color(0x11223380).make_opaque(Color(0xffffff80)),
            Color(0x11223380)
        );
    }

    #[test]
    fn lighten_raises_the_lightness() {
        // The dark `button.hoverBackground`: `button.background` lightened by 20 %.
        assert_eq!(Color(0x0e639cff).lighten(0.2), Color(0x1177bbff));
    }

    #[test]
    fn darken_lowers_the_lightness() {
        // `statusBarItem.errorBackground`: `errorForeground` darkened by 40 %.
        assert_eq!(Color(0xf48771ff).darken(0.4), Color(0xc72e0fff));
        assert_eq!(Color(0xcca700ff).darken(0.4), Color(0x7a6400ff));
        assert_eq!(Color(0x80808080).darken(0.5), Color(0x40404080));
    }

    #[test]
    fn transparent_scales_the_alpha() {
        assert_eq!(Color(0x3c3c3cff).transparent(0.6), Color(0x3c3c3c99));
        assert_eq!(Color(0x79797966).transparent(0.5), Color(0x79797933));
    }
}
