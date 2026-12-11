use desktop_kit::{FilterListItem, FilteredItem, fuzzy_match};
use desktop_models::Branch;
use desktop_state::{BranchGroupKind, CompareBranches, group_branches};
use gpui_kit::SharedString;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum BranchRow {
    Header(BranchGroupKind),
    Item {
        branch: Box<Branch>,
        filtered: FilteredItem,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Direction {
    Up,
    Down,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct BranchRows {
    rows: Vec<BranchRow>,
}

pub(super) fn branch_id(branch: &Branch) -> SharedString {
    SharedString::from(branch.reference.clone())
}

fn matched_items(branches: &[Branch], query: &str) -> Vec<BranchRow> {
    let mut matched: Vec<(u32, BranchRow)> = branches
        .iter()
        .filter_map(|branch| {
            let text = SharedString::from(branch.name.as_str().to_owned());
            let found = fuzzy_match(query, &text)?;
            let filtered = FilteredItem {
                item: FilterListItem {
                    id: branch_id(branch),
                    text,
                },
                matches: found.ranges,
            };
            let row = BranchRow::Item {
                branch: Box::new(branch.clone()),
                filtered,
            };
            Some((found.score, row))
        })
        .collect();
    matched.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
    matched.into_iter().map(|(_, row)| row).collect()
}

impl BranchRows {
    pub(super) fn new(branches: &CompareBranches, query: &str) -> Self {
        let groups = group_branches(
            branches.default_branch.as_ref(),
            &branches.branches,
            &branches.recent_branches,
        );
        let mut rows = Vec::new();
        for group in groups {
            let items = matched_items(&group.branches, query);
            if items.is_empty() {
                continue;
            }
            rows.push(BranchRow::Header(group.kind));
            rows.extend(items);
        }
        Self { rows }
    }

    pub(super) const fn len(&self) -> usize {
        self.rows.len()
    }

    pub(super) fn get(&self, row: usize) -> Option<&BranchRow> {
        self.rows.get(row)
    }

    pub(super) fn branch_at(&self, row: usize) -> Option<&Branch> {
        match self.rows.get(row)? {
            BranchRow::Item { branch, .. } => Some(branch),
            BranchRow::Header(_) => None,
        }
    }

    pub(super) fn is_item(&self, row: usize) -> bool {
        self.branch_at(row).is_some()
    }

    pub(super) fn has_items(&self) -> bool {
        self.first_item().is_some()
    }

    pub(super) fn row_of(&self, id: &SharedString) -> Option<usize> {
        self.rows.iter().position(|row| match row {
            BranchRow::Item { filtered, .. } => &filtered.item.id == id,
            BranchRow::Header(_) => false,
        })
    }

    pub(super) fn first_item(&self) -> Option<usize> {
        (0..self.rows.len()).find(|row| self.is_item(*row))
    }

    pub(super) fn last_item(&self) -> Option<usize> {
        (0..self.rows.len()).rev().find(|row| self.is_item(*row))
    }

    pub(super) fn next_item(&self, from: Option<usize>, direction: Direction) -> Option<usize> {
        let Some(from) = from else {
            return match direction {
                Direction::Down => self.first_item(),
                Direction::Up => self.last_item(),
            };
        };
        match direction {
            Direction::Down => (from.saturating_add(1)..self.rows.len())
                .find(|row| self.is_item(*row))
                .or_else(|| self.first_item()),
            Direction::Up => (0..from)
                .rev()
                .find(|row| self.is_item(*row))
                .or_else(|| self.last_item()),
        }
    }

    pub(super) fn selected_row(
        &self,
        focused: Option<&SharedString>,
        query: &str,
    ) -> Option<usize> {
        focused
            .and_then(|id| self.row_of(id))
            .or_else(|| (!query.is_empty()).then(|| self.first_item()).flatten())
    }
}

#[cfg(test)]
mod tests {
    use desktop_models::{Branch, BranchKind, BranchName, CommitSha};
    use desktop_state::{BranchGroupKind, CompareBranches};
    use gpui_kit::SharedString;

    use super::{BranchRow, BranchRows, Direction};

    fn branch(name: &str) -> Branch {
        Branch {
            name: BranchName::new(name).unwrap(),
            upstream: None,
            tip: CommitSha::new("0123456789abcdef0123456789abcdef01234567").unwrap(),
            kind: BranchKind::Local,
            reference: format!("refs/heads/{name}"),
        }
    }

    fn branches() -> CompareBranches {
        CompareBranches {
            default_branch: Some(branch("main")),
            branches: vec![branch("main"), branch("fix-crash"), branch("feature/dark")],
            recent_branches: Vec::new(),
        }
    }

    fn labels(rows: &BranchRows) -> Vec<String> {
        (0..rows.len())
            .map(|row| match rows.get(row).unwrap() {
                BranchRow::Header(kind) => kind.label().to_owned(),
                BranchRow::Item { branch, .. } => branch.name.as_str().to_owned(),
            })
            .collect()
    }

    #[test]
    fn groups_the_default_branch_before_the_others() {
        let rows = BranchRows::new(&branches(), "");
        assert_eq!(
            labels(&rows),
            [
                "Default branch",
                "main",
                "Other branches",
                "fix-crash",
                "feature/dark"
            ]
        );
        assert!(matches!(
            rows.get(0),
            Some(BranchRow::Header(BranchGroupKind::Default))
        ));
    }

    #[test]
    fn lists_the_recent_branches_between_the_default_and_the_others() {
        let with_recent = CompareBranches {
            recent_branches: vec![branch("feature/dark")],
            ..branches()
        };
        let rows = BranchRows::new(&with_recent, "");
        assert_eq!(
            labels(&rows),
            [
                "Default branch",
                "main",
                "Recent branches",
                "feature/dark",
                "Other branches",
                "fix-crash"
            ]
        );
    }

    #[test]
    fn keeps_only_the_matching_groups() {
        let rows = BranchRows::new(&branches(), "dark");
        assert_eq!(labels(&rows), ["Other branches", "feature/dark"]);
        assert_eq!(rows.selected_row(None, "dark"), Some(1));
        assert!(!BranchRows::new(&branches(), "zzz").has_items());
    }

    #[test]
    fn selects_the_focused_branch_or_the_first_match() {
        let rows = BranchRows::new(&branches(), "");
        let fix = SharedString::from("refs/heads/fix-crash");
        assert_eq!(rows.selected_row(Some(&fix), ""), Some(3));
        assert_eq!(rows.selected_row(None, ""), None);
        let missing = SharedString::from("refs/heads/missing");
        assert_eq!(rows.selected_row(Some(&missing), "a"), Some(1));
    }

    #[test]
    fn moves_between_items_and_wraps() {
        let rows = BranchRows::new(&branches(), "");
        assert_eq!(rows.next_item(None, Direction::Down), Some(1));
        assert_eq!(rows.next_item(None, Direction::Up), Some(4));
        assert_eq!(rows.next_item(Some(1), Direction::Down), Some(3));
        assert_eq!(rows.next_item(Some(3), Direction::Up), Some(1));
        assert_eq!(rows.next_item(Some(4), Direction::Down), Some(1));
        assert_eq!(rows.next_item(Some(1), Direction::Up), Some(4));
        assert_eq!(rows.first_item(), Some(1));
        assert_eq!(rows.last_item(), Some(4));
    }
}
