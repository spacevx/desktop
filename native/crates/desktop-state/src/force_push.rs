use std::collections::HashMap;

use desktop_models::{AheadBehind, CommitSha};

use crate::Tip;

pub type ForcePushBranches = HashMap<String, CommitSha>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ForcePushBranchState {
    #[default]
    NotAvailable,
    Available,
    Recommended,
}

pub fn force_push_branch_state(
    tip: &Tip,
    ahead_behind: Option<AheadBehind>,
    force_push_branches: &ForcePushBranches,
) -> ForcePushBranchState {
    let Some(AheadBehind { ahead, behind }) = ahead_behind else {
        return ForcePushBranchState::NotAvailable;
    };
    if ahead == 0 || behind == 0 {
        return ForcePushBranchState::NotAvailable;
    }
    let is_recommended = match tip {
        Tip::Valid(branch) => force_push_branches
            .get(branch.name.as_str())
            .is_some_and(|sha| *sha == branch.tip),
        Tip::Unknown | Tip::Unborn { .. } | Tip::Detached { .. } => false,
    };
    if is_recommended {
        ForcePushBranchState::Recommended
    } else {
        ForcePushBranchState::Available
    }
}

#[cfg(test)]
mod tests {
    use desktop_models::{AheadBehind, Branch, BranchKind, BranchName, CommitSha};

    use super::{ForcePushBranchState, ForcePushBranches, force_push_branch_state};
    use crate::Tip;

    const REBASED: &str = "0123456789abcdef0123456789abcdef01234567";
    const LATER: &str = "89abcdef0123456789abcdef0123456789abcdef";

    fn tip(sha: &str) -> Tip {
        Tip::Valid(Branch {
            name: BranchName::new("feature").unwrap(),
            upstream: Some(BranchName::new("origin/feature").unwrap()),
            tip: CommitSha::new(sha).unwrap(),
            kind: BranchKind::Local,
            reference: "refs/heads/feature".to_owned(),
        })
    }

    fn rebased() -> ForcePushBranches {
        ForcePushBranches::from([("feature".to_owned(), CommitSha::new(REBASED).unwrap())])
    }

    const DIVERGED: Option<AheadBehind> = Some(AheadBehind {
        ahead: 2,
        behind: 1,
    });

    #[test]
    fn recommends_a_force_push_right_after_a_rebase() {
        assert_eq!(
            force_push_branch_state(&tip(REBASED), DIVERGED, &rebased()),
            ForcePushBranchState::Recommended
        );
    }

    #[test]
    fn only_offers_it_once_the_branch_moved_on() {
        assert_eq!(
            force_push_branch_state(&tip(LATER), DIVERGED, &rebased()),
            ForcePushBranchState::Available
        );
        assert_eq!(
            force_push_branch_state(&tip(REBASED), DIVERGED, &ForcePushBranches::new()),
            ForcePushBranchState::Available
        );
    }

    #[test]
    fn needs_a_diverged_branch() {
        let ahead = Some(AheadBehind {
            ahead: 2,
            behind: 0,
        });
        assert_eq!(
            force_push_branch_state(&tip(REBASED), ahead, &rebased()),
            ForcePushBranchState::NotAvailable
        );
        assert_eq!(
            force_push_branch_state(&tip(REBASED), None, &rebased()),
            ForcePushBranchState::NotAvailable
        );
    }
}
