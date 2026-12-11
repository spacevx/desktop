use gpui_kit::SharedString;

use crate::{FilterListItem, FilteredItem, fuzzy_match};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Step {
    Up,
    Down,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Completions {
    pub(crate) items: Vec<FilteredItem>,
    pub(crate) highlighted: Option<usize>,
}

fn unmatched(text: &SharedString) -> FilteredItem {
    FilteredItem {
        item: FilterListItem {
            id: text.clone(),
            text: text.clone(),
        },
        matches: Vec::new(),
    }
}

fn matched(candidates: &[SharedString], query: &str) -> Vec<FilteredItem> {
    let mut found: Vec<(u32, FilteredItem)> = candidates
        .iter()
        .filter_map(|text| {
            let found = fuzzy_match(query, text)?;
            let item = FilteredItem {
                matches: found.ranges,
                ..unmatched(text)
            };
            Some((found.score, item))
        })
        .collect();
    found.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
    found.into_iter().map(|(_, item)| item).collect()
}

fn wrapped_previous(row: usize, count: usize) -> usize {
    row.checked_sub(1)
        .unwrap_or_else(|| count.saturating_sub(1))
}

fn next_row(step: Step, current: Option<usize>, count: usize) -> Option<usize> {
    let last = count.checked_sub(1)?;
    let current = current.filter(|row| *row <= last);
    Some(match (step, current) {
        (Step::Down, None) => 0,
        (Step::Down, Some(row)) if row == last => 0,
        (Step::Down, Some(row)) => row.saturating_add(1),
        (Step::Up, None) => wrapped_previous(last, count),
        (Step::Up, Some(row)) => wrapped_previous(row, count),
    })
}

impl Completions {
    pub(crate) fn for_query(candidates: &[SharedString], query: &str) -> Self {
        let items = if query.is_empty() {
            candidates.iter().map(unmatched).collect()
        } else {
            matched(candidates, query)
        };
        Self {
            items,
            highlighted: None,
        }
    }

    pub(crate) fn is_visible(&self) -> bool {
        !self.items.is_empty()
    }

    pub(crate) fn step(&mut self, step: Step) -> Option<usize> {
        self.highlighted = next_row(step, self.highlighted, self.items.len());
        self.highlighted
    }

    pub(crate) fn highlighted_text(&self) -> Option<SharedString> {
        let item = self.items.get(self.highlighted?)?;
        Some(item.item.text.clone())
    }

    pub(crate) fn text_at(&self, row: usize) -> Option<SharedString> {
        self.items.get(row).map(|item| item.item.text.clone())
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::SharedString;

    use super::{Completions, Step, next_row};

    fn candidates() -> Vec<SharedString> {
        ["main", "feature/dark-mode", "fix-crash", "origin/main"]
            .into_iter()
            .map(SharedString::new_static)
            .collect()
    }

    fn texts(completions: &Completions) -> Vec<&str> {
        completions
            .items
            .iter()
            .map(|item| item.item.text.as_ref())
            .collect()
    }

    #[test]
    fn lists_every_candidate_in_order_for_an_empty_query() {
        let completions = Completions::for_query(&candidates(), "");
        assert_eq!(
            texts(&completions),
            ["main", "feature/dark-mode", "fix-crash", "origin/main"]
        );
        assert!(completions.items.iter().all(|item| item.matches.is_empty()));
        assert_eq!(completions.highlighted, None);
    }

    #[test]
    fn keeps_the_fuzzy_matches_best_first() {
        let completions = Completions::for_query(&candidates(), "main");
        assert_eq!(texts(&completions), ["main", "origin/main"]);
        assert_eq!(completions.items[0].matches, vec![0..4]);
        assert!(!Completions::for_query(&candidates(), "zzz").is_visible());
    }

    #[test]
    fn steps_like_the_desktop_list() {
        assert_eq!(next_row(Step::Down, None, 4), Some(0));
        assert_eq!(next_row(Step::Down, Some(3), 4), Some(0));
        assert_eq!(next_row(Step::Up, Some(0), 4), Some(3));
        assert_eq!(next_row(Step::Up, None, 4), Some(2));
        assert_eq!(next_row(Step::Up, None, 1), Some(0));
        assert_eq!(next_row(Step::Down, None, 0), None);
    }

    #[test]
    fn reads_the_highlighted_completion() {
        let mut completions = Completions::for_query(&candidates(), "");
        assert_eq!(completions.highlighted_text(), None);
        completions.step(Step::Down);
        completions.step(Step::Down);
        assert_eq!(
            completions.highlighted_text().as_deref(),
            Some("feature/dark-mode")
        );
        assert_eq!(completions.text_at(3).as_deref(), Some("origin/main"));
    }
}
