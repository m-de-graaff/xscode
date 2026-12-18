//! The encodings a file can be reopened or saved with, from VS Code 1.150.0's `SUPPORTED_ENCODINGS`
//! (`src/vs/workbench/services/textfile/common/encoding.ts`, MIT, Copyright (c) Microsoft
//! Corporation). Left out are those `encoding_rs` has no exact match for, as it follows the WHATWG
//! Encoding Standard: ISO 8859-1 and 8859-9 (which it reads as Windows 1252 and 1254), ISO 8859-11
//! (Windows 874), the DOS code pages 437, 850, 852, 857, 865 and 1125, KOI8-RU and KOI8-T,
//! GB 2312 (GBK) and Big5-HKSCS. VS Code's `cp950` is Big5, `cp866` IBM866 and `macroman`
//! Macintosh.

use crate::{Charset, Encoding};

/// An encoding as VS Code's lists show it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Supported {
    /// VS Code's name for it, such as `utf8bom` or `windows1252`.
    pub key: &'static str,
    /// Such as `Western (Windows 1252)`.
    pub label_long: &'static str,
    /// Such as `Windows 1252`: the status bar's.
    pub label_short: &'static str,
    /// Where lists put it.
    pub order: u32,
    pub encoding: Encoding,
}

enum Source {
    Utf8,
    Utf8Bom,
    Utf16Le,
    Utf16Be,
    /// An `encoding_rs` label.
    Legacy(&'static str),
}

#[rustfmt::skip]
const TABLE: &[(&str, Source, &str, &str, u32)] = &[
    ("utf8", Source::Utf8, "UTF-8", "UTF-8", 1),
    ("utf8bom", Source::Utf8Bom, "UTF-8 with BOM", "UTF-8 with BOM", 2),
    ("utf16le", Source::Utf16Le, "UTF-16 LE", "UTF-16 LE", 3),
    ("utf16be", Source::Utf16Be, "UTF-16 BE", "UTF-16 BE", 4),
    ("windows1252", Source::Legacy("windows-1252"), "Western (Windows 1252)", "Windows 1252", 5),
    ("iso88593", Source::Legacy("iso-8859-3"), "Western (ISO 8859-3)", "ISO 8859-3", 7),
    ("iso885915", Source::Legacy("iso-8859-15"), "Western (ISO 8859-15)", "ISO 8859-15", 8),
    ("macroman", Source::Legacy("macintosh"), "Western (Mac Roman)", "Mac Roman", 9),
    ("windows1256", Source::Legacy("windows-1256"), "Arabic (Windows 1256)", "Windows 1256", 11),
    ("iso88596", Source::Legacy("iso-8859-6"), "Arabic (ISO 8859-6)", "ISO 8859-6", 12),
    ("windows1257", Source::Legacy("windows-1257"), "Baltic (Windows 1257)", "Windows 1257", 13),
    ("iso88594", Source::Legacy("iso-8859-4"), "Baltic (ISO 8859-4)", "ISO 8859-4", 14),
    ("iso885914", Source::Legacy("iso-8859-14"), "Celtic (ISO 8859-14)", "ISO 8859-14", 15),
    ("windows1250", Source::Legacy("windows-1250"), "Central European (Windows 1250)", "Windows 1250", 16),
    ("iso88592", Source::Legacy("iso-8859-2"), "Central European (ISO 8859-2)", "ISO 8859-2", 17),
    ("windows1251", Source::Legacy("windows-1251"), "Cyrillic (Windows 1251)", "Windows 1251", 19),
    ("cp866", Source::Legacy("ibm866"), "Cyrillic (CP 866)", "CP 866", 20),
    ("iso88595", Source::Legacy("iso-8859-5"), "Cyrillic (ISO 8859-5)", "ISO 8859-5", 22),
    ("koi8r", Source::Legacy("koi8-r"), "Cyrillic (KOI8-R)", "KOI8-R", 23),
    ("koi8u", Source::Legacy("koi8-u"), "Cyrillic (KOI8-U)", "KOI8-U", 24),
    ("iso885913", Source::Legacy("iso-8859-13"), "Estonian (ISO 8859-13)", "ISO 8859-13", 25),
    ("windows1253", Source::Legacy("windows-1253"), "Greek (Windows 1253)", "Windows 1253", 26),
    ("iso88597", Source::Legacy("iso-8859-7"), "Greek (ISO 8859-7)", "ISO 8859-7", 27),
    ("windows1255", Source::Legacy("windows-1255"), "Hebrew (Windows 1255)", "Windows 1255", 28),
    ("iso88598", Source::Legacy("iso-8859-8"), "Hebrew (ISO 8859-8)", "ISO 8859-8", 29),
    ("iso885910", Source::Legacy("iso-8859-10"), "Nordic (ISO 8859-10)", "ISO 8859-10", 30),
    ("iso885916", Source::Legacy("iso-8859-16"), "Romanian (ISO 8859-16)", "ISO 8859-16", 31),
    ("windows1254", Source::Legacy("windows-1254"), "Turkish (Windows 1254)", "Windows 1254", 32),
    ("windows1258", Source::Legacy("windows-1258"), "Vietnamese (Windows 1258)", "Windows 1258", 35),
    ("gbk", Source::Legacy("gbk"), "Simplified Chinese (GBK)", "GBK", 36),
    ("gb18030", Source::Legacy("gb18030"), "Simplified Chinese (GB18030)", "GB18030", 37),
    ("cp950", Source::Legacy("big5"), "Traditional Chinese (Big5)", "Big5", 38),
    ("shiftjis", Source::Legacy("shift_jis"), "Japanese (Shift JIS)", "Shift JIS", 40),
    ("eucjp", Source::Legacy("euc-jp"), "Japanese (EUC-JP)", "EUC-JP", 41),
    ("euckr", Source::Legacy("euc-kr"), "Korean (EUC-KR)", "EUC-KR", 42),
    ("windows874", Source::Legacy("windows-874"), "Thai (Windows 874)", "Windows 874", 43),
];

/// The encodings, in VS Code's order.
pub fn supported() -> Vec<Supported> {
    TABLE
        .iter()
        .filter_map(|(key, source, label_long, label_short, order)| {
            let (charset, bom) = match source {
                Source::Utf8 => (Charset::Utf8, false),
                Source::Utf8Bom => (Charset::Utf8, true),
                // VS Code writes UTF-16 with a byte order mark.
                Source::Utf16Le => (Charset::Utf16Le, true),
                Source::Utf16Be => (Charset::Utf16Be, true),
                Source::Legacy(label) => (
                    Charset::Legacy(encoding_rs::Encoding::for_label(label.as_bytes())?),
                    false,
                ),
            };
            Some(Supported {
                key,
                label_long,
                label_short,
                order: *order,
                encoding: Encoding { charset, bom },
            })
        })
        .collect()
}

impl Encoding {
    /// How VS Code lists it, `None` for an encoding it does not list.
    pub fn supported(self) -> Option<Supported> {
        supported().into_iter().find(|entry| {
            let same = entry.encoding.charset == self.charset;
            match self.charset {
                Charset::Utf8 => same && entry.encoding.bom == self.bom,
                _ => same,
            }
        })
    }

    /// The status bar's name for it, such as `UTF-8 with BOM`.
    pub fn label_short(self) -> String {
        self.supported()
            .map_or_else(|| self.to_string(), |entry| entry.label_short.to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn find(key: &str) -> Encoding {
        supported()
            .into_iter()
            .find(|entry| entry.key == key)
            .unwrap()
            .encoding
    }

    #[test]
    fn a_chosen_encoding_reads_the_bytes() {
        let decoded = crate::decode_as(b"caf\xe9", find("windows1252"));
        assert_eq!((decoded.text.as_str(), decoded.exact), ("café", true));
        // Not UTF-8: the byte is lost.
        let decoded = crate::decode_as(b"caf\xe9", find("utf8"));
        assert_eq!(
            (decoded.text.as_str(), decoded.exact),
            ("caf\u{fffd}", false)
        );
        // A byte order mark of the encoding is kept as one.
        let decoded = crate::decode_as(b"\xef\xbb\xbfhi", find("utf8"));
        assert_eq!(decoded.text, "hi");
        assert_eq!(decoded.encoding, find("utf8bom"));
        let decoded = crate::decode_as(b"\xff\xfeh\0i\0", find("utf16le"));
        assert_eq!(
            (decoded.text.as_str(), decoded.encoding),
            ("hi", find("utf16le"))
        );
    }

    #[test]
    fn every_listed_encoding_exists() {
        assert_eq!(supported().len(), TABLE.len());
        let orders: Vec<u32> = supported().iter().map(|entry| entry.order).collect();
        assert!(orders.is_sorted());
    }

    #[test]
    fn the_status_bar_names_an_encoding_as_vs_code() {
        assert_eq!(Encoding::UTF8.label_short(), "UTF-8");
        let bom = Encoding {
            charset: Charset::Utf8,
            bom: true,
        };
        assert_eq!(bom.label_short(), "UTF-8 with BOM");
        let utf16 = Encoding {
            charset: Charset::Utf16Le,
            bom: false,
        };
        assert_eq!(utf16.label_short(), "UTF-16 LE");
        let legacy = Encoding::from_id("windows-1252").unwrap();
        assert_eq!(legacy.label_short(), "Windows 1252");
        assert_eq!(legacy.supported().unwrap().key, "windows1252");
        // One VS Code does not list: its own name.
        let other = Encoding::from_id("iso-2022-jp").unwrap();
        assert_eq!(other.label_short(), "ISO-2022-JP");
    }
}
