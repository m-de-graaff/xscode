//! The bytes of a text file to text, and back to the same bytes. Follows VS Code 1.150.0's
//! `src/vs/workbench/services/textfile/common/encoding.ts` for byte order marks, binary files and
//! UTF-16 without a mark. Unlike there, a file that is not valid UTF-8 is not shown as UTF-8 with
//! replacement characters: its encoding is guessed, and the guess has to give the same bytes back.

mod supported;

use std::fmt;

use chardetng::{EncodingDetector, Iso2022JpDetection, Utf8Detection};
use encoding_rs::{EncoderResult, WINDOWS_1252};

pub use supported::{Supported, supported};

/// How many bytes decide whether a file is binary.
const ZERO_BYTE_SAMPLE: usize = 512;
/// How many bytes a guess looks at.
const GUESS_SAMPLE: usize = 64 * 1024;

const UTF8_BOM: &[u8] = &[0xEF, 0xBB, 0xBF];
const UTF16_LE_BOM: &[u8] = &[0xFF, 0xFE];
const UTF16_BE_BOM: &[u8] = &[0xFE, 0xFF];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Charset {
    Utf8,
    Utf16Le,
    Utf16Be,
    Legacy(&'static encoding_rs::Encoding),
}

/// How a file stores its text, and whether it starts with a byte order mark.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Encoding {
    charset: Charset,
    bom: bool,
}

/// The text of a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decoded {
    /// Without the byte order mark.
    pub text: String,
    pub encoding: Encoding,
    /// False when some bytes were not valid and became U+FFFD. Saving loses them.
    pub exact: bool,
}

/// The encoding has no way to write this character.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("{encoding} cannot store the character '{character}'")]
pub struct Unmappable {
    pub character: char,
    pub encoding: Encoding,
}

impl fmt::Display for Encoding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self.charset {
            Charset::Utf8 => "UTF-8",
            Charset::Utf16Le => "UTF-16 LE",
            Charset::Utf16Be => "UTF-16 BE",
            Charset::Legacy(encoding) => encoding.name(),
        })
    }
}

impl Encoding {
    /// UTF-8 without a byte order mark, for new files.
    pub const UTF8: Self = Self {
        charset: Charset::Utf8,
        bom: false,
    };

    pub fn has_bom(self) -> bool {
        self.bom
    }

    /// A name to keep the encoding by, such as `utf8`, `utf8bom` or `windows-1252`.
    pub fn id(self) -> String {
        let name = match self.charset {
            Charset::Utf8 => "utf8",
            Charset::Utf16Le => "utf16le",
            Charset::Utf16Be => "utf16be",
            Charset::Legacy(encoding) => encoding.name(),
        };
        let bom = if self.bom { "bom" } else { "" };
        format!("{}{bom}", name.to_ascii_lowercase())
    }

    /// The encoding of an [`Encoding::id`]. `None` for a name this app does not know.
    pub fn from_id(id: &str) -> Option<Self> {
        let (name, bom) = match id.strip_suffix("bom") {
            Some(name) => (name, true),
            None => (id, false),
        };
        let charset = match name {
            "utf8" => Charset::Utf8,
            "utf16le" => Charset::Utf16Le,
            "utf16be" => Charset::Utf16Be,
            _ if bom => return None,
            _ => Charset::Legacy(encoding_rs::Encoding::for_label(name.as_bytes())?),
        };
        Some(Self { charset, bom })
    }

    /// The bytes of a file with this text, which comes in pieces.
    pub fn encode<'a>(
        self,
        text: impl IntoIterator<Item = &'a str>,
    ) -> Result<Vec<u8>, Unmappable> {
        let mut bytes = Vec::new();
        if self.bom {
            bytes.extend(match self.charset {
                Charset::Utf8 => UTF8_BOM,
                Charset::Utf16Le => UTF16_LE_BOM,
                Charset::Utf16Be => UTF16_BE_BOM,
                Charset::Legacy(_) => &[],
            });
        }
        for piece in text {
            match self.charset {
                Charset::Utf8 => bytes.extend(piece.as_bytes()),
                Charset::Utf16Le => bytes.extend(piece.encode_utf16().flat_map(u16::to_le_bytes)),
                Charset::Utf16Be => bytes.extend(piece.encode_utf16().flat_map(u16::to_be_bytes)),
                Charset::Legacy(legacy) => {
                    let start = bytes.len();
                    let encoded = encode_legacy(legacy, piece, &mut bytes);
                    let lost = encoded.err();
                    let lost = lost.or_else(|| first_changed(legacy, piece, &bytes[start..]));
                    if let Some(character) = lost {
                        return Err(Unmappable {
                            character,
                            encoding: self,
                        });
                    }
                }
            }
        }
        Ok(bytes)
    }
}

/// Adds `text` to `bytes`, or returns the first character that does not exist in the encoding.
/// None of the encodings that get here keep a state between characters.
fn encode_legacy(
    encoding: &'static encoding_rs::Encoding,
    mut text: &str,
    bytes: &mut Vec<u8>,
) -> Result<(), char> {
    let mut encoder = encoding.new_encoder();
    loop {
        // `None` only when the size does not fit in a usize.
        let space = encoder.max_buffer_length_from_utf8_without_replacement(text.len());
        bytes.reserve(space.unwrap_or(text.len()));
        let (result, read) = encoder.encode_from_utf8_to_vec_without_replacement(text, bytes, true);
        match result {
            EncoderResult::InputEmpty => return Ok(()),
            EncoderResult::OutputFull => text = &text[read..],
            EncoderResult::Unmappable(character) => return Err(character),
        }
    }
}

/// The first character that `bytes` has another one for. As browsers do, the Japanese encoders write
/// a few characters as one that looks alike, such as a yen sign as a backslash, without an error.
fn first_changed(
    encoding: &'static encoding_rs::Encoding,
    text: &str,
    bytes: &[u8],
) -> Option<char> {
    let (again, _) = encoding.decode_without_bom_handling(bytes);
    let mut again = again.chars();
    text.chars()
        .find(|character| again.next() != Some(*character))
}

/// The text in the bytes of a file, or `None` when the file seems to be binary.
pub fn decode(bytes: Vec<u8>) -> Option<Decoded> {
    for (bom, charset) in [
        (UTF8_BOM, Charset::Utf8),
        (UTF16_LE_BOM, Charset::Utf16Le),
        (UTF16_BE_BOM, Charset::Utf16Be),
    ] {
        if let Some(body) = bytes.strip_prefix(bom) {
            let (text, exact) = match charset {
                Charset::Utf8 => decode_utf8(body),
                _ => decode_utf16(body, charset),
            };
            let encoding = Encoding { charset, bom: true };
            return Some(Decoded {
                text,
                encoding,
                exact,
            });
        }
    }

    let (text, charset) = match utf16_or_binary(&bytes) {
        Zeros::None => match String::from_utf8(bytes) {
            Ok(text) => (text, Charset::Utf8),
            Err(err) => guess(err.as_bytes()),
        },
        Zeros::Utf16(charset) => {
            let (text, exact) = decode_utf16(&bytes, charset);
            // With bytes that are not valid, it only looked like UTF-16.
            if !exact {
                return None;
            }
            (text, charset)
        }
        Zeros::Binary => return None,
    };
    Some(Decoded {
        text,
        encoding: Encoding {
            charset,
            bom: false,
        },
        exact: true,
    })
}

/// The text in the bytes of a file, read with an encoding the user chose. As VS Code's
/// `getReadEncoding`, a byte order mark of the same encoding is no text, and with UTF-8 makes it
/// UTF-8 with BOM.
pub fn decode_as(bytes: &[u8], encoding: Encoding) -> Decoded {
    let bom = match encoding.charset {
        Charset::Utf8 => UTF8_BOM,
        Charset::Utf16Le => UTF16_LE_BOM,
        Charset::Utf16Be => UTF16_BE_BOM,
        Charset::Legacy(_) => &[],
    };
    let (body, has_bom) = match bytes.strip_prefix(bom).filter(|_| !bom.is_empty()) {
        Some(body) => (body, true),
        None => (bytes, false),
    };
    let (text, exact) = match encoding.charset {
        Charset::Utf8 => decode_utf8(body),
        Charset::Utf16Le | Charset::Utf16Be => decode_utf16(body, encoding.charset),
        Charset::Legacy(legacy) => {
            let (text, errors) = legacy.decode_without_bom_handling(body);
            (text.into_owned(), !errors)
        }
    };
    let bom = match encoding.charset {
        Charset::Utf8 => has_bom,
        _ => encoding.bom,
    };
    Decoded {
        text,
        encoding: Encoding {
            charset: encoding.charset,
            bom,
        },
        exact,
    }
}

fn decode_utf8(bytes: &[u8]) -> (String, bool) {
    match std::str::from_utf8(bytes) {
        Ok(text) => (text.to_owned(), true),
        Err(_) => (String::from_utf8_lossy(bytes).into_owned(), false),
    }
}

fn decode_utf16(bytes: &[u8], charset: Charset) -> (String, bool) {
    let (pairs, rest) = bytes.as_chunks::<2>();
    let units = pairs.iter().map(|pair| match charset {
        Charset::Utf16Be => u16::from_be_bytes(*pair),
        _ => u16::from_le_bytes(*pair),
    });
    let mut exact = rest.is_empty();
    let mut text = String::with_capacity(bytes.len() / 2);
    for unit in char::decode_utf16(units) {
        exact &= unit.is_ok();
        text.push(unit.unwrap_or(char::REPLACEMENT_CHARACTER));
    }
    if !rest.is_empty() {
        text.push(char::REPLACEMENT_CHARACTER);
    }
    (text, exact)
}

enum Zeros {
    None,
    Utf16(Charset),
    Binary,
}

/// Text has no zero bytes, except UTF-16, where for most characters one of the two bytes is zero.
fn utf16_or_binary(bytes: &[u8]) -> Zeros {
    let sample = &bytes[..bytes.len().min(ZERO_BYTE_SAMPLE)];
    if !sample.contains(&0) {
        return Zeros::None;
    }
    let zeros_at = |odd: usize| {
        let mut sample = sample.iter().enumerate();
        sample.all(|(index, byte)| (*byte == 0) == (index % 2 == odd))
    };
    if zeros_at(1) {
        Zeros::Utf16(Charset::Utf16Le)
    } else if zeros_at(0) {
        Zeros::Utf16(Charset::Utf16Be)
    } else {
        Zeros::Binary
    }
}

/// For text that is not UTF-8.
fn guess(bytes: &[u8]) -> (String, Charset) {
    // The ASCII before the first other character says nothing, but the start of its line helps.
    let first = bytes.iter().position(|byte| !byte.is_ascii()).unwrap_or(0);
    let start = bytes[..first].iter().rposition(|byte| *byte == b'\n');
    let sample = &bytes[start
        .map_or(0, |at| at + 1)
        .max(first.saturating_sub(GUESS_SAMPLE / 2))..];
    let cut = sample.len() > GUESS_SAMPLE;
    let mut detector = EncodingDetector::new(Iso2022JpDetection::Deny);
    detector.feed(&sample[..sample.len().min(GUESS_SAMPLE)], !cut);
    let guessed = detector.guess(None, Utf8Detection::Deny);

    let exact = guessed
        .decode_without_bom_handling_and_without_replacement(bytes)
        .filter(|text| {
            let mut again = Vec::with_capacity(bytes.len());
            encode_legacy(guessed, text, &mut again).is_ok() && again == bytes
        });
    match exact {
        Some(text) => (text.into_owned(), Charset::Legacy(guessed)),
        // Every byte is a character in Windows 1252, so this always gives the same bytes back.
        None => (
            WINDOWS_1252
                .decode_without_bom_handling(bytes)
                .0
                .into_owned(),
            Charset::Legacy(WINDOWS_1252),
        ),
    }
}
