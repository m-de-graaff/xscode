//! What was searched before, for Up and Down in the Search view's inputs: VS Code 1.150.0's
//! `HistoryNavigator` (`src/vs/base/common/history.ts`, over `ArrayNavigator` of
//! `navigator.ts`) and the history part of `HistoryInputBox`
//! (`src/vs/base/browser/ui/inputbox/inputBox.ts`). MIT, Copyright (c) Microsoft Corporation.

#[cfg(test)]
mod tests {
    use super::*;

    fn navigator(items: &[&str], limit: usize) -> HistoryNavigator {
        HistoryNavigator::new(items.iter().map(|item| (*item).to_owned()), limit)
    }

    fn some(value: &str) -> Option<String> {
        Some(value.to_owned())
    }

    /// `toArray`: the entries, walked from the first.
    fn to_array(navigator: &mut HistoryNavigator) -> Vec<String> {
        let mut result = Vec::new();
        navigator.first();
        if let Some(current) = navigator.current() {
            result.push(current);
            while let Some(next) = navigator.next() {
                result.push(next);
            }
        }
        result
    }

    // `history.test.ts`, "History Navigator".

    #[test]
    fn create_reduces_the_input_to_limit() {
        let mut navigator = navigator(&["1", "2", "3", "4"], 2);
        assert_eq!(to_array(&mut navigator), ["3", "4"]);
    }

    #[test]
    fn create_sets_the_position_after_last() {
        let mut navigator = navigator(&["1", "2", "3", "4"], 100);
        assert_eq!(navigator.current(), None);
        assert!(navigator.is_nowhere());
        assert!(!navigator.is_first());
        assert!(!navigator.is_last());
        assert_eq!(navigator.next(), None);
        assert_eq!(navigator.previous(), some("4"));
        assert!(!navigator.is_nowhere());
        assert!(!navigator.is_first());
        assert!(navigator.is_last());
    }

    #[test]
    fn last_returns_last_element() {
        let mut navigator = navigator(&["1", "2", "3", "4"], 100);
        assert_eq!(navigator.first(), some("1"));
        assert_eq!(navigator.last(), some("4"));
        assert!(!navigator.is_first());
        assert!(navigator.is_last());
    }

    #[test]
    fn first_returns_first_element() {
        let mut navigator = navigator(&["1", "2", "3", "4"], 3);
        assert_eq!(navigator.first(), some("2"));
        assert!(navigator.is_first());
        assert!(!navigator.is_last());
    }

    #[test]
    fn next_returns_next_element() {
        let mut navigator = navigator(&["1", "2", "3", "4"], 3);
        navigator.first();
        assert_eq!(navigator.next(), some("3"));
        assert_eq!(navigator.next(), some("4"));
        assert_eq!(navigator.next(), None);
    }

    #[test]
    fn previous_returns_previous_element() {
        let mut navigator = navigator(&["1", "2", "3", "4"], 3);
        assert_eq!(navigator.previous(), some("4"));
        assert_eq!(navigator.previous(), some("3"));
        assert_eq!(navigator.previous(), some("2"));
        assert_eq!(navigator.previous(), None);
    }

    #[test]
    fn next_on_last_element_returns_null_and_remains_on_last() {
        let mut navigator = navigator(&["1", "2", "3", "4"], 3);
        navigator.first();
        navigator.last();
        assert!(navigator.is_last());
        assert_eq!(navigator.current(), some("4"));
        assert_eq!(navigator.next(), None);
        // Stepping past the last element, is no longer "last".
        assert!(!navigator.is_last());
    }

    #[test]
    fn previous_on_first_element_returns_null_and_remains_on_first() {
        let mut navigator = navigator(&["1", "2", "3", "4"], 3);
        navigator.first();
        assert!(navigator.is_first());
        assert_eq!(navigator.current(), some("2"));
        assert_eq!(navigator.previous(), None);
        assert!(navigator.is_first());
    }

    #[test]
    fn add_reduces_the_input_to_limit() {
        let mut navigator = navigator(&["1", "2", "3", "4"], 2);
        navigator.add("5");
        assert_eq!(to_array(&mut navigator), ["4", "5"]);
    }

    #[test]
    fn adding_existing_element_changes_the_position() {
        let mut navigator = navigator(&["1", "2", "3", "4"], 5);
        navigator.add("2");
        assert_eq!(to_array(&mut navigator), ["1", "3", "4", "2"]);
    }

    #[test]
    fn add_resets_the_navigator_to_last() {
        let mut navigator = navigator(&["1", "2", "3", "4"], 3);
        navigator.first();
        navigator.add("5");
        assert_eq!(navigator.previous(), some("5"));
        assert!(navigator.is_last());
        assert_eq!(navigator.next(), None);
        assert!(!navigator.is_last());
    }

    #[test]
    fn adding_an_existing_item_changes_the_order() {
        let mut navigator = navigator(&["1", "2", "3"], 10);
        navigator.add("1");
        assert_eq!(to_array(&mut navigator), ["2", "3", "1"]);
    }

    #[test]
    fn previous_returns_null_if_the_current_position_is_the_first_one() {
        let mut navigator = navigator(&["1", "2", "3"], 10);
        navigator.first();
        assert_eq!(navigator.previous(), None);
        assert!(navigator.is_first());
    }

    #[test]
    fn previous_returns_object_if_the_current_position_is_not_the_first_one() {
        let mut navigator = navigator(&["1", "2", "3"], 10);
        navigator.first();
        navigator.next();
        assert_eq!(navigator.previous(), some("1"));
    }

    #[test]
    fn next_returns_null_if_the_current_position_is_the_last_one() {
        let mut navigator = navigator(&["1", "2", "3"], 10);
        navigator.last();
        assert!(navigator.is_last());
        assert_eq!(navigator.next(), None);
        assert!(!navigator.is_last());
    }

    #[test]
    fn next_returns_object_if_the_current_position_is_not_the_last_one() {
        let mut navigator = navigator(&["1", "2", "3"], 10);
        navigator.last();
        navigator.previous();
        assert_eq!(navigator.next(), some("3"));
    }

    #[test]
    fn clear() {
        let mut navigator = navigator(&["a", "b", "c"], 10);
        assert_eq!(navigator.previous(), some("c"));
        navigator.clear();
        assert_eq!(navigator.current(), None);
        assert!(navigator.is_nowhere());
    }

    // The rest is this module's: `HistoryInputBox`'s Up and Down.

    #[test]
    fn up_keeps_what_was_typed_and_down_comes_back_to_it() {
        let mut history = InputHistory::new(vec!["one".into(), "two".into()]);
        assert_eq!(history.show_previous("three"), some("two"));
        assert_eq!(history.show_previous("two"), some("one"));
        // At the first, Up stays there.
        assert_eq!(history.show_previous("one"), some("one"));
        assert_eq!(history.show_next("one"), "two");
        assert_eq!(history.show_next("two"), "three");
        // Past the last, the input is cleared.
        assert_eq!(history.show_next("three"), "");
        assert_eq!(history.items(), ["one", "two", "three"]);
    }

    #[test]
    fn an_empty_input_adds_nothing_and_an_empty_history_gives_nothing() {
        let mut history = InputHistory::default();
        assert_eq!(history.show_previous(""), None);
        assert_eq!(history.show_next(""), "");
        assert!(history.items().is_empty());
        history.add("a", false);
        history.add("a", false);
        assert_eq!(history.items(), ["a"]);
        history.add("b", false);
        history.add("a", true);
        assert_eq!(history.items(), ["b", "a"]);
    }
}
