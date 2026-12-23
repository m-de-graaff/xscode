#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A picture of 1 by 1 pixel.
    pub(crate) const DOT: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk\
                                  +M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";

    pub(crate) fn dot() -> Vec<u8> {
        base64::engine::general_purpose::STANDARD
            .decode(DOT)
            .unwrap()
    }

    fn at(src: &str) -> Option<Source> {
        let document = Path::new(r"C:\work\docs\readme.md");
        resolve(src, Some(document), Some(Path::new(r"C:\work")))
    }

    fn file(path: &str) -> Option<Source> {
        Some(Source::File(path.into()))
    }

    #[test]
    fn a_path_is_from_the_document_or_from_the_folder() {
        assert_eq!(at("a.png"), file(r"C:\work\docs\a.png"));
        assert_eq!(
            at("./b/a%20b.png?raw=true#x"),
            file(r"C:\work\docs\b\a b.png")
        );
        assert_eq!(at("../a.png"), file(r"C:\work\a.png"));
        assert_eq!(at("/img/a.png"), file(r"C:\work\img\a.png"));
        assert_eq!(at("file:///C:/work/a.png"), file(r"C:\work\a.png"));
    }

    #[test]
    fn only_the_open_folder_and_safe_addresses_are_allowed() {
        assert_eq!(at("../../a.png"), None);
        assert_eq!(at("file:///C:/other/a.png"), None);
        assert_eq!(at("http://example.com/a.png"), None);
        assert_eq!(at("vscode:a"), None);
        let web = "https://example.com/a.png?b#c";
        assert_eq!(at(web), Some(Source::Web(web.into())));
    }

    /// `resources.test.ts`: "Uses the document directory outside a workspace".
    #[test]
    fn uses_the_document_directory_outside_a_workspace() {
        let document = Path::new(r"C:\outside\docs\readme.md");
        let at = |src: &str| resolve(src, Some(document), Some(Path::new(r"C:\work")));
        assert_eq!(at("a.png"), file(r"C:\outside\docs\a.png"));
        assert_eq!(at("/a.png"), file(r"C:\outside\docs\a.png"));
        assert_eq!(at("../a.png"), None);
        assert_eq!(at("file:///C:/work/a.png"), None);
        // A document that is not saved has no folder.
        assert_eq!(resolve("a.png", None, None), None);
    }

    #[test]
    fn data_is_base64_or_text() {
        assert_eq!(
            data_bytes(&format!("data:image/png;base64,{DOT}")),
            Some(dot())
        );
        let svg = data_bytes("data:image/svg+xml,%3Csvg%3E").unwrap();
        assert_eq!(svg, b"<svg>");
        assert_eq!(format_of(&svg), Some(ImageFormat::Svg));
        assert_eq!(format_of(&dot()), Some(ImageFormat::Png));
        assert_eq!(format_of(b"text"), None);
    }
}
