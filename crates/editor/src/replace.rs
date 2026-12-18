//! What a match is replaced with. Follows VS Code 1.150.0's
//! `src/vs/editor/contrib/find/browser/replacePattern.ts` and
//! `buildReplaceStringWithCasePreserved` in `src/vs/base/common/search.ts`.

/// A replace string, parsed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplacePattern {
    pieces: Vec<ReplacePiece>,
    /// Only a text: nothing depends on the match.
    is_static: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReplacePiece {
    Static(String),
    /// Group `index` of the match, 0 for the whole match, with `\u`, `\U`, `\l` and `\L` before it.
    Match {
        index: usize,
        case_ops: Vec<char>,
    },
}

impl ReplacePattern {
    /// The replace string as it is, for a search that is not a regular expression.
    pub fn from_static(value: &str) -> Self {
        Self::new(vec![ReplacePiece::Static(value.to_owned())])
    }

    pub fn new(pieces: Vec<ReplacePiece>) -> Self {
        let is_static = match &*pieces {
            [] => return Self::from_static(""),
            [ReplacePiece::Static(_)] => true,
            _ => false,
        };
        Self { pieces, is_static }
    }

    /// `parseReplaceString`, for a regular expression:
    ///
    /// - `\n`, `\t` and `\\` are a line feed, a tab and a backslash
    /// - `\u` and `\l` change the case of the next character of the group behind them, `\U` and
    ///   `\L` of all of it
    /// - `$$` is a `$`, `$&` and `$0` the whole match, `$1` to `$99` a group
    ///
    /// Everything else stays as it is.
    pub fn parse(replace: &str) -> Self {
        let chars: Vec<char> = replace.chars().collect();
        let mut builder = Builder::default();
        let mut case_ops = Vec::new();
        let mut i = 0;
        while i < chars.len() {
            match chars[i] {
                '\\' => {
                    i += 1;
                    let Some(&next) = chars.get(i) else { break };
                    match next {
                        '\\' | 'n' | 't' => {
                            builder.unchanged(&chars, i - 1);
                            let value = match next {
                                'n' => "\n",
                                't' => "\t",
                                _ => "\\",
                            };
                            builder.static_value(value, i + 1);
                        }
                        'u' | 'U' | 'l' | 'L' => {
                            builder.unchanged(&chars, i - 1);
                            builder.static_value("", i + 1);
                            case_ops.push(next);
                        }
                        _ => {}
                    }
                }
                '$' => {
                    i += 1;
                    let Some(&next) = chars.get(i) else { break };
                    match next {
                        '$' => {
                            builder.unchanged(&chars, i - 1);
                            builder.static_value("$", i + 1);
                        }
                        '0' | '&' => {
                            builder.unchanged(&chars, i - 1);
                            builder.match_index(0, i + 1, std::mem::take(&mut case_ops));
                        }
                        '1'..='9' => {
                            let mut index = next as usize - '0' as usize;
                            if let Some(digit) = chars.get(i + 1).and_then(|c| c.to_digit(10)) {
                                i += 1;
                                index = index * 10 + digit as usize;
                                builder.unchanged(&chars, i - 2);
                            } else {
                                builder.unchanged(&chars, i - 1);
                            }
                            builder.match_index(index, i + 1, std::mem::take(&mut case_ops));
                        }
                        _ => {}
                    }
                }
                _ => {}
            }
            i += 1;
        }
        builder.finish(&chars)
    }

    /// The parts, as `parse` found them.
    pub fn pieces(&self) -> &[ReplacePiece] {
        &self.pieces
    }

    /// Whether the replace string uses the match: then the search has to capture its groups.
    pub fn has_replacement_patterns(&self) -> bool {
        !self.is_static
    }

    /// The text for a match. `matches` holds the whole match and its groups, `None` when they
    /// were not captured.
    pub fn build(&self, matches: Option<&[String]>, preserve_case: bool) -> String {
        if self.is_static {
            let [ReplacePiece::Static(value)] = &*self.pieces else {
                unreachable!("a static pattern has one piece");
            };
            return if preserve_case {
                with_case_preserved(matches, value)
            } else {
                value.clone()
            };
        }
        let mut result = String::new();
        for piece in &self.pieces {
            match piece {
                ReplacePiece::Static(value) => result.push_str(value),
                ReplacePiece::Match { index, case_ops } => {
                    let value = substitute(*index, matches);
                    result.push_str(&apply_case_ops(&value, case_ops));
                }
            }
        }
        result
    }
}

/// Group `index`, or as many of its digits as name a group with the rest behind it. `$` and the
/// digits when no group fits, as JavaScript does.
fn substitute(mut index: usize, matches: Option<&[String]>) -> String {
    let Some(matches) = matches else {
        return String::new();
    };
    if index == 0 {
        return matches[0].clone();
    }
    let mut remainder = String::new();
    while index > 0 {
        if index < matches.len() {
            return format!("{}{remainder}", matches[index]);
        }
        remainder.insert(0, char::from_digit((index % 10) as u32, 10).unwrap_or('0'));
        index /= 10;
    }
    format!("${remainder}")
}

fn apply_case_ops(value: &str, case_ops: &[char]) -> String {
    if case_ops.is_empty() {
        return value.to_owned();
    }
    let mut result = String::new();
    let mut op = 0;
    for (byte, c) in value.char_indices() {
        let Some(&kind) = case_ops.get(op) else {
            result.push_str(&value[byte..]);
            break;
        };
        match kind {
            'U' => result.extend(c.to_uppercase()),
            'u' => {
                result.extend(c.to_uppercase());
                op += 1;
            }
            'L' => result.extend(c.to_lowercase()),
            'l' => {
                result.extend(c.to_lowercase());
                op += 1;
            }
            _ => result.push(c),
        }
    }
    result
}

/// `ReplacePieceBuilder`
#[derive(Default)]
struct Builder {
    last: usize,
    pieces: Vec<ReplacePiece>,
    current: String,
}

impl Builder {
    /// The text since the last piece, up to char `to`, stays as it is.
    fn unchanged(&mut self, chars: &[char], to: usize) {
        self.current.extend(&chars[self.last..to]);
        self.last = to;
    }

    fn static_value(&mut self, value: &str, to: usize) {
        self.current.push_str(value);
        self.last = to;
    }

    fn match_index(&mut self, index: usize, to: usize, case_ops: Vec<char>) {
        if !self.current.is_empty() {
            let value = std::mem::take(&mut self.current);
            self.pieces.push(ReplacePiece::Static(value));
        }
        self.pieces.push(ReplacePiece::Match { index, case_ops });
        self.last = to;
    }

    fn finish(mut self, chars: &[char]) -> ReplacePattern {
        self.unchanged(chars, chars.len());
        if !self.current.is_empty() {
            self.pieces.push(ReplacePiece::Static(self.current));
        }
        ReplacePattern::new(self.pieces)
    }
}

/// `buildReplaceStringWithCasePreserved`: `pattern` in the case of the match: all capitals, all
/// small letters or a capital first. Parts between `-` or `_` each keep their own case.
pub fn with_case_preserved(matches: Option<&[String]>, pattern: &str) -> String {
    let Some(found) = matches.and_then(|matches| matches.first()) else {
        return pattern.to_owned();
    };
    if found.is_empty() {
        return pattern.to_owned();
    }
    let hyphens = same_parts(found, pattern, '-');
    let underscores = same_parts(found, pattern, '_');
    if hyphens && !underscores {
        return by_parts(found, pattern, '-');
    }
    if !hyphens && underscores {
        return by_parts(found, pattern, '_');
    }
    let first = found.chars().next().unwrap_or_default();
    if found.to_uppercase() == *found {
        pattern.to_uppercase()
    } else if found.to_lowercase() == *found {
        pattern.to_lowercase()
    } else if first.to_lowercase().ne(std::iter::once(first)) && !pattern.is_empty() {
        with_first(pattern, |c| c.to_uppercase().collect())
    } else if first.to_uppercase().ne(std::iter::once(first)) && !pattern.is_empty() {
        with_first(pattern, |c| c.to_lowercase().collect())
    } else {
        pattern.to_owned()
    }
}

fn with_first(text: &str, change: impl Fn(char) -> String) -> String {
    let mut chars = text.chars();
    let first = chars.next().map(change).unwrap_or_default();
    first + chars.as_str()
}

/// Both have the separator, as often.
fn same_parts(found: &str, pattern: &str, separator: char) -> bool {
    found.contains(separator)
        && pattern.contains(separator)
        && found.split(separator).count() == pattern.split(separator).count()
}

fn by_parts(found: &str, pattern: &str, separator: char) -> String {
    let parts: Vec<String> = pattern
        .split(separator)
        .zip(found.split(separator))
        .map(|(part, found)| with_case_preserved(Some(&[found.to_owned()]), part))
        .collect();
    parts.join(&separator.to_string())
}
