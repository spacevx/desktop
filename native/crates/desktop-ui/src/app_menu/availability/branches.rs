use desktop_state::{RepositoryState, Tip};

use super::TipKind;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum BranchPlacement {
    #[default]
    NonDefault,
    Default,
}

impl BranchPlacement {
    pub(crate) fn of(repository: &RepositoryState) -> Self {
        match (repository.tip(), repository.default_branch()) {
            (Tip::Valid(branch), Some(default)) if branch.name == default.name => Self::Default,
            (Tip::Valid(_) | Tip::Unknown | Tip::Unborn { .. } | Tip::Detached { .. }, _) => {
                Self::NonDefault
            }
        }
    }
}

pub(crate) const fn can_create_branch(tip: TipKind) -> bool {
    match tip {
        TipKind::Unknown | TipKind::Unborn => false,
        TipKind::Detached | TipKind::Unpublished | TipKind::Published => true,
    }
}

pub(crate) const fn can_rename_branch(tip: TipKind, placement: BranchPlacement) -> bool {
    match tip {
        TipKind::Unborn | TipKind::Detached => false,
        TipKind::Unknown | TipKind::Unpublished => true,
        TipKind::Published => matches!(placement, BranchPlacement::NonDefault),
    }
}

pub(crate) const fn can_delete_branch(tip: TipKind, placement: BranchPlacement) -> bool {
    match tip {
        TipKind::Unborn | TipKind::Detached => false,
        TipKind::Unknown | TipKind::Unpublished | TipKind::Published => {
            matches!(placement, BranchPlacement::NonDefault)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{BranchPlacement, can_create_branch, can_delete_branch, can_rename_branch};
    use crate::app_menu::availability::TipKind;

    const TIPS: [TipKind; 5] = [
        TipKind::Unknown,
        TipKind::Unborn,
        TipKind::Detached,
        TipKind::Unpublished,
        TipKind::Published,
    ];

    #[test]
    fn creating_needs_a_known_tip_with_commits() {
        let allowed = TIPS.map(can_create_branch);
        assert_eq!(allowed, [false, false, true, true, true]);
    }

    #[test]
    fn the_published_default_branch_cannot_be_renamed() {
        let other = TIPS.map(|tip| can_rename_branch(tip, BranchPlacement::NonDefault));
        let default = TIPS.map(|tip| can_rename_branch(tip, BranchPlacement::Default));
        assert_eq!(other, [true, false, false, true, true]);
        assert_eq!(default, [true, false, false, true, false]);
    }

    #[test]
    fn the_default_branch_cannot_be_deleted() {
        let other = TIPS.map(|tip| can_delete_branch(tip, BranchPlacement::NonDefault));
        let default = TIPS.map(|tip| can_delete_branch(tip, BranchPlacement::Default));
        assert_eq!(other, [true, false, false, true, true]);
        assert_eq!(default, [false; 5]);
    }
}
