//! What was searched before, for Up and Down in the Search view's inputs: VS Code 1.150.0's
//! `HistoryNavigator` (`src/vs/base/common/history.ts`, over `ArrayNavigator` of
//! `navigator.ts`) and the history part of `HistoryInputBox`
//! (`src/vs/base/browser/ui/inputbox/inputBox.ts`). MIT, Copyright (c) Microsoft Corporation.

/// The inputs keep 100 entries each.
pub const HISTORY_LIMIT: usize = 100;

/// The entries, oldest first, and where the navigation is: `-1` before the first, `len` after
/// the last, as `ArrayNavigator`'s index.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryNavigator {
    items: Vec<String>,
    limit: usize,
    index: isize,
}

impl HistoryNavigator {
    /// `new HistoryNavigator(new Set(items), limit)`: the navigation starts after the last.
    pub fn new(items: impl IntoIterator<Item = String>, limit: usize) -> Self {
        let mut navigator = Self {
            items: Vec::new(),
            limit,
            index: 0,
        };
        for item in items {
            navigator.items.retain(|old| *old != item);
            navigator.items.push(item);
        }
        navigator.changed();
        navigator
    }

    /// `getHistory()`.
    pub fn items(&self) -> &[String] {
        &self.items
    }

    /// `add`: at the end, moved there when it was already in; the navigation starts again.
    pub fn add(&mut self, item: &str) {
        self.items.retain(|old| old != item);
        self.items.push(item.to_owned());
        self.changed();
    }

    /// `next()`: past the last it gives nothing.
    pub fn next(&mut self) -> Option<String> {
        self.index = (self.index + 1).min(self.end());
        self.current()
    }

    /// `previous()`: nothing at the first, where it stays.
    pub fn previous(&mut self) -> Option<String> {
        if self.position() != Some(0) {
            self.index = (self.index - 1).max(-1);
            return self.current();
        }
        None
    }

    pub fn current(&self) -> Option<String> {
        usize::try_from(self.index)
            .ok()
            .and_then(|index| self.items.get(index))
            .cloned()
    }

    pub fn first(&mut self) -> Option<String> {
        self.index = 0;
        self.current()
    }

    pub fn last(&mut self) -> Option<String> {
        self.index = self.end() - 1;
        self.current()
    }

    #[cfg(test)]
    pub fn is_first(&self) -> bool {
        self.position() == Some(0)
    }

    #[cfg(test)]
    pub fn is_last(&self) -> bool {
        self.position().is_some_and(|at| at + 1 >= self.items.len())
    }

    #[cfg(test)]
    pub fn is_nowhere(&self) -> bool {
        self.current().is_none()
    }

    pub fn has(&self, item: &str) -> bool {
        self.items.iter().any(|old| old == item)
    }

    #[cfg(test)]
    pub fn clear(&mut self) {
        self.items.clear();
        self.changed();
    }

    fn end(&self) -> isize {
        isize::try_from(self.items.len()).unwrap_or(isize::MAX)
    }

    /// `_currentPosition()`.
    fn position(&self) -> Option<usize> {
        let current = self.current()?;
        self.items.iter().position(|item| *item == current)
    }

    /// `_onChange`: keeps the last `limit` and starts after the last.
    fn changed(&mut self) {
        if self.items.len() > self.limit {
            let cut = self.items.len() - self.limit;
            self.items.drain(..cut);
        }
        self.index = self.end();
    }
}

/// An input's history, as `HistoryInputBox` moves through it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputHistory {
    navigator: HistoryNavigator,
}

impl Default for InputHistory {
    fn default() -> Self {
        Self::new(Vec::new())
    }
}

impl InputHistory {
    pub fn new(items: Vec<String>) -> Self {
        Self {
            navigator: HistoryNavigator::new(items, HISTORY_LIMIT),
        }
    }

    pub fn items(&self) -> &[String] {
        self.navigator.items()
    }

    /// `addToHistory(always)`: the value, unless it is empty or, without `always`, the entry
    /// the navigation is on.
    pub fn add(&mut self, value: &str, always: bool) {
        if !value.is_empty() && (always || Some(value.to_owned()) != self.current_value()) {
            self.navigator.add(value);
        }
    }

    /// `showPreviousValue` (Up): the entry before, the value first kept when it is new. `None`
    /// leaves the input as it is.
    pub fn show_previous(&mut self, value: &str) -> Option<String> {
        if !self.navigator.has(value) {
            self.add(value, false);
        }
        let mut previous = self.previous_value();
        if previous.as_deref() == Some(value) {
            previous = self.previous_value();
        }
        previous
    }

    /// `showNextValue` (Down): the entry after, or an empty input past the last.
    pub fn show_next(&mut self, value: &str) -> String {
        if !self.navigator.has(value) {
            self.add(value, false);
        }
        let mut next = self.navigator.next();
        if next.as_deref() == Some(value) {
            next = self.navigator.next();
        }
        next.unwrap_or_default()
    }

    /// `getCurrentValue`: the entry the navigation is on, or the last, stepping past it.
    fn current_value(&mut self) -> Option<String> {
        match self.navigator.current() {
            Some(current) if !current.is_empty() => Some(current),
            _ => {
                let last = self.navigator.last();
                self.navigator.next();
                last
            }
        }
    }

    /// `getPreviousValue`.
    fn previous_value(&mut self) -> Option<String> {
        self.navigator
            .previous()
            .filter(|value| !value.is_empty())
            .or_else(|| self.navigator.first())
    }
}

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
