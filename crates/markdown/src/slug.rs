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
