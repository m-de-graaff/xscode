//! Ported from VS Code 1.150.0, `src/vs/workbench/services/textfile/test` (MIT, Copyright (c)
//! Microsoft Corporation): `node/encoding/encoding.test.ts` and the encodings of
//! `common/textFileService.io.test.ts`. The files in `fixtures` come from there too.

use buffer::{Edit, Eol, Range, TextBuffer};
use encoding::{Decoded, Encoding, decode};
use proptest::prelude::*;

fn fixture(name: &str) -> Vec<u8> {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/");
    std::fs::read(format!("{dir}{name}")).unwrap()
}

/// What opening and saving a file gives, without an edit.
fn saved(decoded: &Decoded) -> Vec<u8> {
    let buffer = TextBuffer::exact(&decoded.text, Eol::CrLf);
    decoded.encoding.encode(buffer.chunks()).unwrap()
}

#[test]
fn the_encoding_is_found_and_the_file_stays_the_same() {
    for (name, encoding, bom) in [
        ("empty.txt", "UTF-8", false),
        ("some_ansi.css", "UTF-8", false),
        ("some_file.css", "UTF-8", false),
        ("some.json.png", "UTF-8", false),
        ("some.xml.png", "UTF-8", false),
        ("some.css.qwoff", "UTF-8", true),
        ("some_utf8.css", "UTF-8", false),
        ("some_utf16le.css", "UTF-16 LE", true),
        ("some_utf16be.css", "UTF-16 BE", true),
        ("utf16_le_nobom.txt", "UTF-16 LE", false),
        ("utf16_be_nobom.txt", "UTF-16 BE", false),
        ("some.cp1252.txt", "windows-1252", false),
        ("some.shiftjis.txt", "Shift_JIS", false),
        // VS Code guesses Windows 1252 unless a setting names the candidates.
        ("some.shiftjis.1.txt", "Shift_JIS", false),
    ] {
        let bytes = fixture(name);
        let decoded = decode(bytes.clone()).unwrap_or_else(|| panic!("{name} is text"));
        assert_eq!(decoded.encoding.to_string(), encoding, "{name}");
        assert_eq!(decoded.encoding.has_bom(), bom, "{name}");
        assert!(decoded.exact, "{name}");
        assert!(!decoded.text.starts_with('\u{FEFF}'), "{name}");
        assert_eq!(saved(&decoded), bytes, "{name}");
    }
}

#[test]
fn binary_files_are_not_text() {
    assert_eq!(decode(fixture("some.png.txt")), None);
    assert_eq!(decode(b"\0\0\0Hello World\0".to_vec()), None);
    // An odd number of bytes is not UTF-16.
    assert_eq!(decode(b"a\0b\0c".to_vec()), None);
}

#[test]
fn legacy_text_is_read() {
    let text = |bytes: &[u8]| decode(bytes.to_vec()).unwrap().text;
    assert!(
        decode(fixture("some.cp1252.txt"))
            .unwrap()
            .text
            .contains('ö')
    );
    assert_eq!(
        text(b"Private = \"Pers\xF6nliche Information\""),
        "Private = \"Persönliche Information\""
    );
}

#[test]
fn a_byte_order_mark_stays_in_an_empty_file() {
    for bom in [&b"\xEF\xBB\xBF"[..], b"\xFF\xFE", b"\xFE\xFF"] {
        let decoded = decode(bom.to_vec()).unwrap();
        assert_eq!(decoded.text, "");
        assert_eq!(saved(&decoded), bom);
    }
}

#[test]
fn bytes_that_are_not_valid_are_reported() {
    // Half a surrogate pair, half a character, and UTF-8 with a mark that is not UTF-8.
    for bytes in [
        &b"\xFF\xFEa\0\x00\xD8"[..],
        b"\xFF\xFEa\0b",
        b"\xEF\xBB\xBF\xFF",
    ] {
        let decoded = decode(bytes.to_vec()).unwrap();
        assert!(!decoded.exact);
        assert!(decoded.text.ends_with('\u{FFFD}'));
    }
}

#[test]
fn a_character_the_encoding_lacks_is_an_error() {
    let western = decode(b"caf\xE9 cr\xE8me br\xFBl\xE9e".to_vec())
        .unwrap()
        .encoding;
    assert_eq!(western.encode(["€ é"]).unwrap(), b"\x80 \xE9");
    let error = western.encode(["ab", "c🐶d"]).unwrap_err();
    assert_eq!(error.character, '🐶');
    assert_eq!(
        error.to_string(),
        "windows-1252 cannot store the character '🐶'"
    );
    assert_eq!(Encoding::UTF8.encode(["🐶"]).unwrap(), "🐶".as_bytes());
}

#[test]
fn a_character_that_would_come_back_as_another_is_an_error() {
    // The encoder writes these as a backslash, a tilde and a full-width minus, without an error.
    let japanese = decode(fixture("some.shiftjis.txt")).unwrap().encoding;
    for character in ['\u{A5}', '\u{203E}', '\u{2212}'] {
        let text = format!("日本{character}a");
        let error = japanese.encode([text.as_str()]).unwrap_err();
        assert_eq!(error.character, character);
    }
    assert!(japanese.encode(["日本\\~\u{FF0D}"]).is_ok());
}

#[test]
fn an_edit_changes_only_its_own_line() {
    let decoded = decode(b"\xEF\xBB\xBFone\r\ntwo\nthree\rfour\r\n".to_vec()).unwrap();
    let mut buffer = TextBuffer::exact(&decoded.text, Eol::CrLf);
    buffer
        .apply_edits(&[Edit::new(Range::new(2, 4, 2, 4), "!")])
        .unwrap();
    let bytes = decoded.encoding.encode(buffer.chunks()).unwrap();
    assert_eq!(bytes, b"\xEF\xBB\xBFone\r\ntwo!\nthree\rfour\r\n");
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2000))]

    /// The promise of P09: what is opened as text and saved has the same bytes.
    #[test]
    fn files_round_trip_byte_for_byte(
        bom in prop::sample::select(vec![&b""[..], b"\xEF\xBB\xBF", b"\xFF\xFE", b"\xFE\xFF"]),
        body in prop_oneof![
            prop::collection::vec(any::<u8>(), 0..200),
            prop::collection::vec(1..=255u8, 0..200),
            prop::collection::vec(prop::sample::select(b"a\r\n\x81\xE9\x40\xA4\xFE".to_vec()), 0..60),
            "\\PC{0,60}".prop_map(String::into_bytes),
            "[a\r\n\u{FEFF}é📚]{0,60}".prop_map(String::into_bytes),
            "[a\r\n\u{FEFF}é📚]{0,60}"
                .prop_map(|text| text.encode_utf16().flat_map(u16::to_le_bytes).collect()),
        ],
    ) {
        let bytes = [bom, &body].concat();
        if let Some(decoded) = decode(bytes.clone()) {
            prop_assert!(decoded.exact || !bom.is_empty(), "only a wrong mark can lose bytes");
            if decoded.exact {
                prop_assert_eq!(saved(&decoded), bytes);
            }
        }
    }
}

#[test]
fn an_encoding_is_found_again_by_its_id() {
    let mut ids = Vec::new();
    for name in [
        "some_utf8.css",
        "some.css.qwoff",
        "some_utf16le.css",
        "utf16_be_nobom.txt",
        "some.cp1252.txt",
        "some.shiftjis.txt",
    ] {
        let encoding = decode(fixture(name)).unwrap().encoding;
        assert_eq!(Encoding::from_id(&encoding.id()), Some(encoding), "{name}");
        ids.push(encoding.id());
    }
    assert_eq!(
        ids,
        [
            "utf8",
            "utf8bom",
            "utf16lebom",
            "utf16be",
            "windows-1252",
            "shift_jis"
        ]
    );
    assert_eq!(Encoding::from_id("klingon"), None);
    assert_eq!(Encoding::from_id("windows-1252bom"), None);
}
