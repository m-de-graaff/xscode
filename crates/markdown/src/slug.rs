//! The ids of headings, as VS Code 1.150.0's
//! `extensions/markdown-language-features/src/slugify.ts` makes them, after GitHub's (MIT,
//! Copyright (c) Microsoft Corporation).

use std::collections::HashMap;
use std::sync::LazyLock;

use regex::Regex;

/// `githubSlugReplaceRegex`, by what its ranges are: everything but letters, marks, digits, `_`
/// and its like, `-` and the space.
static REMOVED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"[^\p{Alphabetic}\p{M}\p{Nd}\p{Nl}\p{Pc}\- ]").expect("a valid pattern")
});

/// The slug of a heading's text.
pub fn slug(heading: &str) -> String {
    let lower = heading.trim().to_lowercase();
    REMOVED.replace_all(&lower, "").replace(' ', "-")
}

/// Makes the slugs of a document's headings: the second heading with the same text ends in `-1`.
#[derive(Debug, Default)]
pub struct SlugBuilder {
    seen: HashMap<String, usize>,
}

impl SlugBuilder {
    pub fn add(&mut self, heading: &str) -> String {
        let value = slug(heading);
        if let Some(count) = self.seen.get_mut(&value) {
            *count += 1;
            return slug(&format!("{value}-{count}"));
        }
        self.seen.insert(value.clone(), 0);
        value
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_heading_is_lower_case_with_dashes_and_without_signs() {
        assert_eq!(slug("Hello World"), "hello-world");
        assert_eq!(slug("  What's new?  "), "whats-new");
        assert_eq!(slug("a_b - c.d (e)"), "a_b---cd-e");
        assert_eq!(slug("Größe & Maß"), "größe--maß");
        assert_eq!(slug("日本語 の 見出し"), "日本語-の-見出し");
        assert_eq!(slug("🚀 Start"), "-start");
        assert_eq!(slug("x² ½"), "x-");
    }

    #[test]
    fn a_heading_said_twice_is_numbered() {
        let mut slugs = SlugBuilder::default();
        assert_eq!(slugs.add("Usage"), "usage");
        assert_eq!(slugs.add("Usage"), "usage-1");
        assert_eq!(slugs.add("usage"), "usage-2");
        assert_eq!(slugs.add("Other"), "other");
    }
}
