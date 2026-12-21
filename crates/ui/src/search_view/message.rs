//! The line under the Search view's inputs: how many results, or why there are none, with the
//! links that VS Code 1.150.0's `searchView.ts` puts there (`updateSearchResultCount`,
//! `onSearchComplete`, `buildResultCountMessage`). MIT, Copyright (c) Microsoft Corporation.

#[cfg(test)]
mod tests {
    use super::*;

    fn text(parts: &[MessagePart]) -> String {
        parts
            .iter()
            .map(|part| match part {
                MessagePart::Text(text) => text.clone(),
                MessagePart::Link(label, _) => format!("[{label}]"),
            })
            .collect()
    }

    fn scope(includes: &str, excludes: &str) -> Scope {
        Scope {
            includes: includes.into(),
            excludes: excludes.into(),
            only_open_editors: false,
            use_excludes: true,
        }
    }

    fn found(matches: usize, files: usize) -> Found {
        Found {
            files,
            matches,
            ..Found::default()
        }
    }

    #[test]
    fn the_count_says_result_or_results_and_file_or_files() {
        assert_eq!(result_count(1, 1), "1 result in 1 file");
        assert_eq!(result_count(1, 2), "1 result in 2 files");
        assert_eq!(result_count(2, 1), "2 results in 1 file");
        assert_eq!(result_count(5, 3), "5 results in 3 files");
    }

    #[test]
    fn results_show_the_count_and_what_was_left_out() {
        let parts = message(&found(3, 2), false, &scope("", ""));
        assert_eq!(text(&parts), "3 results in 2 files");
        let wide = Scope {
            only_open_editors: true,
            use_excludes: false,
            ..scope("", "")
        };
        assert_eq!(
            text(&message(&found(1, 1), true, &wide)),
            "1 result in 1 file - exclude settings and ignore files are disabled ([enable]) - \
             searching only in open files ([disable])"
        );
    }

    #[test]
    fn nothing_found_says_where_it_looked_and_what_to_do() {
        let none = found(0, 0);
        assert!(message(&none, false, &scope("", "")).is_empty());
        assert_eq!(
            text(&message(&none, true, &scope("", ""))),
            "No results found. Review your configured exclusions and check your gitignore files \
             - [Open Settings]"
        );
        assert_eq!(
            text(&message(&none, true, &scope("src", "*.md"))),
            "No results found in 'src' excluding '*.md' - [Search again in all files]"
        );
        assert_eq!(
            text(&message(&none, true, &scope("src", ""))),
            "No results found in 'src' - [Search again in all files]"
        );
        assert_eq!(
            text(&message(&none, true, &scope("", "*.md"))),
            "No results found excluding '*.md' - [Search again in all files]"
        );
        let open = Scope {
            only_open_editors: true,
            ..scope("a", "")
        };
        assert_eq!(
            text(&message(&none, true, &open)),
            "No results found in open editors matching 'a' - [Search again in all files]"
        );
        let cancelled = Found {
            cancelled: true,
            ..none
        };
        assert_eq!(
            text(&message(&cancelled, true, &scope("src", ""))),
            "Search was canceled before any results could be found - [Search again]"
        );
    }
}
