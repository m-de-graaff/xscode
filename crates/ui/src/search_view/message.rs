//! The line under the Search view's inputs: how many results, or why there are none, with the
//! links that VS Code 1.150.0's `searchView.ts` puts there (`updateSearchResultCount`,
//! `onSearchComplete`, `buildResultCountMessage`). MIT, Copyright (c) Microsoft Corporation.

/// `searchMaxResultsWarning`: shown under the line when `search.maxResults` cut the search.
pub const MAX_RESULTS_WARNING: &str = "The result set only contains a subset of all matches. Be \
                                       more specific in your search to narrow down the results.";

/// What a link in the line does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MessageLink {
    /// `rerunSearch.message`.
    SearchAgain,
    /// `rerunSearchInAll.message`: without the files to include and exclude.
    SearchAgainInAllFiles,
    /// `openSettings.message`.
    OpenSettings,
    /// `excludes.enable`: turns Use Exclude Settings and Ignore Files back on.
    EnableExcludes,
    /// `openEditors.disable`: searches the whole folder again.
    DisableOpenEditors,
}

/// A piece of the line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MessagePart {
    Text(String),
    Link(&'static str, MessageLink),
}

/// What a search found, so far or in all.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Found {
    pub files: usize,
    pub matches: usize,
    /// It was stopped before it ended.
    pub cancelled: bool,
    /// `search.maxResults` stopped it.
    pub limit_hit: bool,
}

/// Where the search looked: the inputs as they were when it started.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Scope {
    pub includes: String,
    pub excludes: String,
    pub only_open_editors: bool,
    pub use_excludes: bool,
}

/// `buildResultCountMessage`.
pub fn result_count(matches: usize, files: usize) -> String {
    match (matches, files) {
        (1, 1) => format!("{matches} result in {files} file"),
        (1, _) => format!("{matches} result in {files} files"),
        (_, 1) => format!("{matches} results in {files} file"),
        _ => format!("{matches} results in {files} files"),
    }
}

/// The line: the count while there are results (`updateSearchResultCount`), and once a search
/// found nothing, why (`onSearchComplete`). Nothing while a search has found nothing yet.
pub fn message(found: &Found, done: bool, scope: &Scope) -> Vec<MessagePart> {
    let text = |text: &str| MessagePart::Text(text.to_owned());
    if found.files > 0 {
        let mut parts = vec![MessagePart::Text(result_count(found.matches, found.files))];
        if !scope.use_excludes {
            parts.extend([
                text(" - exclude settings and ignore files are disabled ("),
                MessagePart::Link("enable", MessageLink::EnableExcludes),
                text(")"),
            ]);
        }
        if scope.only_open_editors {
            parts.extend([
                text(" - searching only in open files ("),
                MessagePart::Link("disable", MessageLink::DisableOpenEditors),
                text(")"),
            ]);
        }
        return parts;
    }
    if !done {
        return Vec::new();
    }
    let (includes, excludes) = (scope.includes.as_str(), scope.excludes.as_str());
    let (has_includes, has_excludes) = (!includes.is_empty(), !excludes.is_empty());
    let message = if found.cancelled {
        "Search was canceled before any results could be found - ".to_owned()
    } else if scope.only_open_editors {
        match (has_includes, has_excludes) {
            (true, true) => format!(
                "No results found in open editors matching '{includes}' excluding '{excludes}' - "
            ),
            (true, false) => format!("No results found in open editors matching '{includes}' - "),
            (false, true) => format!("No results found in open editors excluding '{excludes}' - "),
            (false, false) => "No results found in open editors. Review your configured \
                               exclusions and check your gitignore files - "
                .to_owned(),
        }
    } else {
        match (has_includes, has_excludes) {
            (true, true) => {
                format!("No results found in '{includes}' excluding '{excludes}' - ")
            }
            (true, false) => format!("No results found in '{includes}' - "),
            (false, true) => format!("No results found excluding '{excludes}' - "),
            (false, false) => "No results found. Review your configured exclusions and check \
                               your gitignore files - "
                .to_owned(),
        }
    };
    let link = if found.cancelled {
        MessagePart::Link("Search again", MessageLink::SearchAgain)
    } else if has_includes || has_excludes {
        MessagePart::Link(
            "Search again in all files",
            MessageLink::SearchAgainInAllFiles,
        )
    } else {
        MessagePart::Link("Open Settings", MessageLink::OpenSettings)
    };
    vec![MessagePart::Text(message), link]
}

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
