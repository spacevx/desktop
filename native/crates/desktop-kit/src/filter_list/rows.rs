use std::ops::Range;

use gpui_kit::SharedString;

use crate::fuzzy::fuzzy_match;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FilterListItem {
    pub id: SharedString,
    pub text: SharedString,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FilterListGroup {
    pub header: Option<SharedString>,
    pub items: Vec<FilterListItem>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FilteredItem {
    pub item: FilterListItem,
    pub matches: Vec<Range<usize>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Row {
    Header(SharedString),
    Item(FilteredItem),
}

impl Row {
    pub(super) fn label(&self) -> SharedString {
        match self {
            Self::Header(header) => header.clone(),
            Self::Item(filtered) => filtered.item.text.clone(),
        }
    }
}

pub(super) fn filtered_rows(groups: &[FilterListGroup], query: &str) -> Vec<Row> {
    let mut rows = Vec::new();
    for group in groups {
        let mut matched: Vec<(u32, FilteredItem)> = group
            .items
            .iter()
            .filter_map(|item| {
                let found = fuzzy_match(query, &item.text)?;
                let filtered = FilteredItem {
                    item: item.clone(),
                    matches: found.ranges,
                };
                Some((found.score, filtered))
            })
            .collect();
        if matched.is_empty() {
            continue;
        }
        matched.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
        rows.extend(group.header.clone().map(Row::Header));
        rows.extend(matched.into_iter().map(|(_, item)| Row::Item(item)));
    }
    rows
}

pub(super) fn is_item(rows: &[Row], index: usize) -> bool {
    matches!(rows.get(index), Some(Row::Item(_)))
}

pub(super) fn row_of(rows: &[Row], id: &SharedString) -> Option<usize> {
    rows.iter().position(|row| match row {
        Row::Item(filtered) => filtered.item.id == *id,
        Row::Header(_) => false,
    })
}

#[cfg(test)]
mod tests {
    use gpui_kit::SharedString;

    use super::{FilterListGroup, FilterListItem, Row, filtered_rows, is_item, row_of};

    fn item(name: &'static str) -> FilterListItem {
        FilterListItem {
            id: SharedString::new_static(name),
            text: SharedString::new_static(name),
        }
    }

    fn groups() -> Vec<FilterListGroup> {
        vec![
            FilterListGroup {
                header: Some(SharedString::new_static("Default branch")),
                items: vec![item("main")],
            },
            FilterListGroup {
                header: Some(SharedString::new_static("Other branches")),
                items: vec![item("fix-crash"), item("feature/dark-mode")],
            },
        ]
    }

    fn texts(rows: &[Row]) -> Vec<&str> {
        rows.iter()
            .map(|row| match row {
                Row::Header(header) => header.as_ref(),
                Row::Item(filtered) => filtered.item.text.as_ref(),
            })
            .collect()
    }

    #[test]
    fn keeps_every_group_without_a_query() {
        let rows = filtered_rows(&groups(), "");
        assert_eq!(
            texts(&rows),
            vec![
                "Default branch",
                "main",
                "Other branches",
                "fix-crash",
                "feature/dark-mode"
            ]
        );
    }

    #[test]
    fn drops_groups_without_matches() {
        let rows = filtered_rows(&groups(), "dark");
        assert_eq!(texts(&rows), vec!["Other branches", "feature/dark-mode"]);
        assert!(!is_item(&rows, 0));
        assert!(is_item(&rows, 1));
    }

    #[test]
    fn orders_matches_by_score_within_a_group() {
        let rows = filtered_rows(&groups(), "f");
        assert_eq!(
            texts(&rows),
            vec!["Other branches", "fix-crash", "feature/dark-mode"]
        );
        let rows = filtered_rows(&groups(), "fea");
        assert_eq!(texts(&rows), vec!["Other branches", "feature/dark-mode"]);
    }

    #[test]
    fn finds_the_row_of_an_item() {
        let rows = filtered_rows(&groups(), "");
        assert_eq!(
            row_of(&rows, &SharedString::new_static("fix-crash")),
            Some(3)
        );
        assert_eq!(row_of(&rows, &SharedString::new_static("missing")), None);
    }
}
