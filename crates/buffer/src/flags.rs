//! What kinds of characters a text contains, so rendering can take shortcuts later. Follows
//! `isBasicASCII` and `containsRTL` in VS Code's `src/vs/base/common/strings.ts`.

/// Anything but tab, line breaks and the printable ASCII characters.
pub(crate) fn has_non_basic_ascii(text: &str) -> bool {
    text.bytes()
        .any(|b| !matches!(b, b'\t' | b'\n' | b'\r' | 0x20..=0x7e))
}

/// Any character with the bidirectional class "R" or "AL" (Hebrew, Arabic and others).
pub(crate) fn has_rtl(text: &str) -> bool {
    text.chars().any(is_rtl)
}

fn is_rtl(c: char) -> bool {
    // Below the first one: nearly all text, so answer it first.
    c >= '\u{05BE}'
        && matches!(c,
            '\u{05BE}' | '\u{05C0}' | '\u{05C3}' | '\u{05C6}' | '\u{05D0}'..='\u{05F4}'
            | '\u{0608}' | '\u{060B}' | '\u{060D}' | '\u{061B}'..='\u{064A}'
            | '\u{066D}'..='\u{066F}' | '\u{0671}'..='\u{06D5}' | '\u{06E5}' | '\u{06E6}'
            | '\u{06EE}' | '\u{06EF}' | '\u{06FA}'..='\u{0710}' | '\u{0712}'..='\u{072F}'
            | '\u{074D}'..='\u{07A5}' | '\u{07B1}'..='\u{07EA}' | '\u{07F4}' | '\u{07F5}'
            | '\u{07FA}' | '\u{07FE}'..='\u{0815}' | '\u{081A}' | '\u{0824}' | '\u{0828}'
            | '\u{0830}'..='\u{0858}' | '\u{085E}'..='\u{088E}' | '\u{08A0}'..='\u{08C9}'
            | '\u{200F}' | '\u{FB1D}' | '\u{FB1F}'..='\u{FB28}' | '\u{FB2A}'..='\u{FD3D}'
            | '\u{FD50}'..='\u{FDC7}' | '\u{FDF0}'..='\u{FDFC}' | '\u{FE70}'..='\u{FEFC}'
            | '\u{10800}'..='\u{1091B}' | '\u{10920}'..='\u{10A00}' | '\u{10A10}'..='\u{10A35}'
            | '\u{10A40}'..='\u{10AE4}' | '\u{10AEB}'..='\u{10B35}' | '\u{10B40}'..='\u{10BFF}'
            | '\u{10C00}'..='\u{10D23}' | '\u{10E80}'..='\u{10EA9}' | '\u{10EAD}'..='\u{10F45}'
            | '\u{10F51}'..='\u{10F81}' | '\u{10F86}'..='\u{10FF6}' | '\u{1E800}'..='\u{1E8CF}'
            | '\u{1E900}'..='\u{1E943}' | '\u{1E94B}'..='\u{1EBFF}' | '\u{1EC00}'..='\u{1EEBB}')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn basic_ascii_is_tab_line_breaks_and_printable() {
        assert!(!has_non_basic_ascii("a~ \t\r\n"));
        assert!(has_non_basic_ascii("\u{7f}"));
        assert!(has_non_basic_ascii("\u{0}"));
        assert!(has_non_basic_ascii("Zürich"));
    }

    #[test]
    fn rtl_is_what_vs_code_calls_rtl() {
        // The count and the checksum come from running VS Code's regular expression over every
        // char in Node.
        let rtl = ('\0'..=char::MAX).filter(|&c| is_rtl(c));
        let (count, checksum) = rtl.fold((0, 0), |(count, sum): (u32, u64), c| {
            (count + 1, (sum * 31 + u64::from(c)) % 1_000_000_007)
        });
        assert_eq!((count, checksum), (4677, 210_119_810));
        assert!(has_rtl("Hello זוהי"));
        assert!(!has_rtl("Hello Zürich 📚"));
    }
}
