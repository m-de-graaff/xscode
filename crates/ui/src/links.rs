#[cfg(test)]
mod tests {
    use super::*;

    // `openDocumentLink.test.ts`

    #[test]
    fn recognizes_absolute_links_without_treating_relative_links_as_uris() {
        assert_eq!(
            scheme("https://github.com/microsoft/vscode/issues/123").as_deref(),
            Some("https")
        );
        assert_eq!(
            scheme("agent-host-session://copilotcli/session-id?chat=chat-id").as_deref(),
            Some("agent-host-session")
        );
        assert_eq!(
            scheme("file:///workspace/readme.md").as_deref(),
            Some("file")
        );
        assert_eq!(scheme("C:/workspace/readme.md"), None);
        assert_eq!(scheme(r"C:\workspace\readme.md"), None);
        assert_eq!(scheme("./readme.md"), None);
    }

    #[test]
    fn converts_link_positions_and_ranges_to_selections() {
        let select = |fragment: &str| {
            selection_of(fragment).map(|selection| {
                let (anchor, head) = (selection.anchor, selection.head);
                [anchor.line, anchor.column, head.line, head.column]
            })
        };
        assert_eq!(select("4,5"), Some([4, 5, 4, 5]));
        assert_eq!(select("L6,7-L8,9"), Some([6, 7, 8, 9]));
        assert_eq!(select("12"), Some([12, 1, 12, 1]));
        assert_eq!(select("l12-14"), Some([12, 1, 14, 1]));
        // Backwards.
        assert_eq!(select("L8,9-L6,7"), Some([6, 7, 8, 9]));
        assert_eq!(select("L0"), None);
        assert_eq!(select("L3-L0"), None);
        assert_eq!(select("usage"), None);
        assert_eq!(select("L1,"), None);
    }

    #[test]
    fn resolves_absolute_external_links() {
        let document = Path::new("/workspace/readme.md");
        let href = "https://example.com/docs#section";
        assert_eq!(
            resolve(href, Some(document), None),
            Some(Target::External(href.to_owned()))
        );
        assert_eq!(resolve("vscode:extension/a", Some(document), None), None);
    }

    // `urlToUri.test.ts`: "Absolute File" and "Relative File". Its addresses of the web are not
    // changed at all here.

    #[test]
    fn a_file_is_relative_to_the_document() {
        let root = Path::new(if cfg!(windows) { r"C:\root" } else { "/root" });
        let document = root.join("home").join("readme.md");
        let path = |href: &str| match resolve(href, Some(&document), Some(root)) {
            Some(Target::Path { path, fragment }) => (path, fragment),
            other => panic!("{other:?}"),
        };
        let absolute = if cfg!(windows) {
            "file:///C:/root/test.txt"
        } else {
            "file:///root/test.txt"
        };
        assert_eq!(path(absolute), (root.join("test.txt"), None));
        assert_eq!(
            path("./file.ext"),
            (document.with_file_name("file.ext"), None)
        );
        assert_eq!(
            path("../a%20b.md#caf%C3%A9"),
            (root.join("a b.md"), Some("café".to_owned()))
        );
        assert_eq!(path("/docs/#"), (root.join("docs"), None));
    }
}
