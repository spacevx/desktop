use desktop_state::CompareForm;

use super::{CommitAction, MenuEntry};

fn restrict_entry(entry: MenuEntry, form: &CompareForm) -> Option<MenuEntry> {
    match entry {
        MenuEntry::Item {
            action: Some(CommitAction::Amend(_) | CommitAction::Undo),
            ..
        } => None,
        MenuEntry::Item {
            label,
            action: Some(CommitAction::Reset),
        } => Some(MenuEntry::disabled(label)),
        MenuEntry::Item {
            label,
            action: Some(CommitAction::Revert),
        } if !form.can_revert_commits() => Some(MenuEntry::disabled(label)),
        entry @ (MenuEntry::Separator | MenuEntry::Item { .. }) => Some(entry),
    }
}

pub(super) fn restrict(entries: Vec<MenuEntry>, form: &CompareForm) -> Vec<MenuEntry> {
    if form.allows_history_edits() {
        return entries;
    }
    entries
        .into_iter()
        .filter_map(|entry| restrict_entry(entry, form))
        .collect()
}

#[cfg(test)]
mod tests {
    use desktop_models::{AheadBehind, Branch, BranchKind, BranchName, CommitSha};
    use desktop_state::{BranchComparison, CommitLocation, CompareForm, ComparisonMode};

    use super::{CommitAction, MenuEntry, restrict};

    fn entries() -> Vec<MenuEntry> {
        vec![
            MenuEntry::enabled_when(
                "Amend commit…",
                true,
                CommitAction::Amend(CommitLocation::Local),
            ),
            MenuEntry::enabled_when("Undo commit…", true, CommitAction::Undo),
            MenuEntry::enabled_when("Reset to commit…", true, CommitAction::Reset),
            MenuEntry::enabled_when("Checkout commit", true, CommitAction::Checkout),
            MenuEntry::enabled_when("Revert changes in commit", true, CommitAction::Revert),
            MenuEntry::Separator,
        ]
    }

    fn form(mode: ComparisonMode) -> CompareForm {
        CompareForm::Branch(BranchComparison {
            branch: Branch {
                name: BranchName::new("feature").unwrap(),
                upstream: None,
                tip: CommitSha::new("0123456789abcdef0123456789abcdef01234567").unwrap(),
                kind: BranchKind::Local,
                reference: "refs/heads/feature".to_owned(),
            },
            mode,
            ahead_behind: AheadBehind {
                ahead: 1,
                behind: 2,
            },
        })
    }

    fn enabled(entries: &[MenuEntry]) -> Vec<(&str, bool)> {
        entries
            .iter()
            .filter_map(|entry| match entry {
                MenuEntry::Item { label, action } => Some((label.as_str(), action.is_some())),
                MenuEntry::Separator => None,
            })
            .collect()
    }

    #[test]
    fn keeps_the_history_menu_unchanged() {
        assert_eq!(restrict(entries(), &CompareForm::History), entries());
    }

    #[test]
    fn removes_history_edits_from_a_comparison() {
        let behind = restrict(entries(), &form(ComparisonMode::Behind));
        assert_eq!(
            enabled(&behind),
            [
                ("Reset to commit…", false),
                ("Checkout commit", true),
                ("Revert changes in commit", false),
            ]
        );
        let ahead = restrict(entries(), &form(ComparisonMode::Ahead));
        assert_eq!(
            enabled(&ahead),
            [
                ("Reset to commit…", false),
                ("Checkout commit", true),
                ("Revert changes in commit", true),
            ]
        );
    }
}
