//! Line endings. Follows VS Code's `src/vs/editor/common/core/misc/eolCounter.ts` and the choice
//! of line ending in `pieceTreeTextBufferBuilder.ts`.

use std::borrow::Cow;

/// The line ending a buffer uses for every line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Eol {
    Lf,
    CrLf,
}

impl Eol {
    pub fn as_str(self) -> &'static str {
        match self {
            Eol::Lf => "\n",
            Eol::CrLf => "\r\n",
        }
    }
}

/// How often each line ending occurs in a text.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct EolCounts {
    cr: usize,
    lf: usize,
    crlf: usize,
}

impl EolCounts {
    pub(crate) fn of(text: &str) -> Self {
        let mut counts = Self::default();
        let mut after_cr = false;
        for byte in text.bytes() {
            match byte {
                b'\n' if after_cr => {
                    counts.cr -= 1;
                    counts.crlf += 1;
                }
                b'\n' => counts.lf += 1,
                b'\r' => counts.cr += 1,
                _ => {}
            }
            after_cr = byte == b'\r';
        }
        counts
    }

    /// CRLF when more than half of the line endings contain a \r; `default` when there are none.
    pub(crate) fn dominant(&self, default: Eol) -> Eol {
        let total = self.cr + self.lf + self.crlf;
        if total == 0 {
            default
        } else if (self.cr + self.crlf) * 2 > total {
            Eol::CrLf
        } else {
            Eol::Lf
        }
    }

    pub(crate) fn are_all(&self, eol: Eol) -> bool {
        self.cr == 0
            && match eol {
                Eol::Lf => self.crlf == 0,
                Eol::CrLf => self.lf == 0,
            }
    }
}

/// `text` with every \r\n, \r and \n replaced by `eol`.
pub fn normalize(text: &str, eol: Eol) -> Cow<'_, str> {
    if EolCounts::of(text).are_all(eol) {
        return Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(['\r', '\n']) {
        out.push_str(&rest[..at]);
        out.push_str(eol.as_str());
        let len = if rest[at..].starts_with("\r\n") { 2 } else { 1 };
        rest = &rest[at + len..];
    }
    out.push_str(rest);
    Cow::Owned(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_each_line_ending_once() {
        assert_eq!(
            EolCounts::of("a\r\nb\rc\nd\r\r\n"),
            EolCounts {
                cr: 2,
                lf: 1,
                crlf: 2
            }
        );
    }

    #[test]
    fn crlf_needs_more_than_half() {
        assert_eq!(EolCounts::of("a\r\nb\n").dominant(Eol::CrLf), Eol::Lf);
        assert_eq!(EolCounts::of("a\r\nb\r\nc\n").dominant(Eol::Lf), Eol::CrLf);
        assert_eq!(EolCounts::of("abc").dominant(Eol::CrLf), Eol::CrLf);
    }

    #[test]
    fn normalizes_every_kind() {
        assert_eq!(normalize("a\r\nb\rc\nd\r", Eol::Lf), "a\nb\nc\nd\n");
        assert_eq!(
            normalize("a\r\nb\rc\nd\r", Eol::CrLf),
            "a\r\nb\r\nc\r\nd\r\n"
        );
    }

    #[test]
    fn leaves_normalized_text_alone() {
        assert!(matches!(normalize("a\nb", Eol::Lf), Cow::Borrowed(_)));
        assert!(matches!(normalize("a\r\nb", Eol::CrLf), Cow::Borrowed(_)));
        assert!(matches!(normalize("ab", Eol::CrLf), Cow::Borrowed(_)));
    }
}
