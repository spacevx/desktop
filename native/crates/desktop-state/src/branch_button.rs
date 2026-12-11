use desktop_models::{Branch, CheckoutProgress};

use crate::Tip;

const CURRENT_BRANCH: &str = "Current branch";
const DETACHED_HEAD: &str = "Detached HEAD";
const DETACHED_HEAD_TOOLTIP: &str = "Currently on a detached HEAD";
const SWITCHING_BRANCH: &str = "Switching to branch";
const PERCENT: f64 = 100.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BranchButtonIcon {
    Branch,
    Commit,
    Sync,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FoldoutAccess {
    CanOpen,
    Blocked,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BranchButtonState {
    pub title: String,
    pub description: String,
    pub tooltip: String,
    pub icon: BranchButtonIcon,
    pub foldout: FoldoutAccess,
    pub progress: Option<f64>,
}

fn resting_state(tip: &Tip, branches: &[Branch]) -> Option<BranchButtonState> {
    let state = |title: String, tooltip: String| BranchButtonState {
        title,
        description: CURRENT_BRANCH.to_owned(),
        tooltip,
        icon: BranchButtonIcon::Branch,
        foldout: FoldoutAccess::CanOpen,
        progress: None,
    };
    match tip {
        Tip::Unknown => None,
        Tip::Unborn { reference } => {
            let has_branches = branches
                .iter()
                .any(|branch| !branch.is_desktop_fork_remote_branch());
            let foldout = if has_branches {
                FoldoutAccess::CanOpen
            } else {
                FoldoutAccess::Blocked
            };
            Some(BranchButtonState {
                foldout,
                ..state(reference.clone(), format!("Current branch is {reference}"))
            })
        }
        Tip::Detached { sha } => Some(BranchButtonState {
            description: DETACHED_HEAD.to_owned(),
            icon: BranchButtonIcon::Commit,
            ..state(
                format!("On {}", sha.short()),
                DETACHED_HEAD_TOOLTIP.to_owned(),
            )
        }),
        Tip::Valid(branch) => Some(state(branch.name.to_string(), branch.name.to_string())),
    }
}

fn checkout_description(progress: &CheckoutProgress) -> String {
    let step = &progress.step;
    let description = step
        .description
        .clone()
        .or_else(|| step.title.clone())
        .unwrap_or_else(|| SWITCHING_BRANCH.to_owned());
    if step.value > 0.0 {
        let percentage = (step.value.clamp(0.0, 1.0) * PERCENT).round();
        format!("{description} ({percentage}%)")
    } else {
        description
    }
}

pub fn branch_button_state(
    tip: &Tip,
    branches: &[Branch],
    checkout_progress: Option<&CheckoutProgress>,
) -> Option<BranchButtonState> {
    let resting = resting_state(tip, branches)?;
    let Some(progress) = checkout_progress else {
        return Some(resting);
    };
    Some(BranchButtonState {
        title: progress.target.clone(),
        description: checkout_description(progress),
        tooltip: format!("Checking out {}", progress.target),
        icon: BranchButtonIcon::Sync,
        foldout: FoldoutAccess::Blocked,
        progress: Some(progress.step.value.clamp(0.0, 1.0)),
    })
}

#[cfg(test)]
mod tests {
    use desktop_models::{
        Branch, BranchKind, BranchName, CheckoutProgress, CommitSha, ProgressStep,
    };

    use super::{BranchButtonIcon, FoldoutAccess, branch_button_state};
    use crate::Tip;

    const SHA: &str = "0123456789abcdef0123456789abcdef01234567";

    fn branch(name: &str, kind: BranchKind) -> Branch {
        Branch {
            name: BranchName::new(name).unwrap(),
            upstream: None,
            tip: CommitSha::new(SHA).unwrap(),
            kind,
            reference: format!("refs/heads/{name}"),
        }
    }

    #[test]
    fn hides_the_button_while_the_tip_is_unknown() {
        assert_eq!(branch_button_state(&Tip::Unknown, &[], None), None);
    }

    #[test]
    fn names_the_current_branch() {
        let tip = Tip::Valid(branch("feature/toolbar", BranchKind::Local));
        let state = branch_button_state(&tip, &[], None).unwrap();
        assert_eq!(state.title, "feature/toolbar");
        assert_eq!(state.description, "Current branch");
        assert_eq!(state.tooltip, "feature/toolbar");
        assert_eq!(state.icon, BranchButtonIcon::Branch);
        assert_eq!(state.foldout, FoldoutAccess::CanOpen);
        assert_eq!(state.progress, None);
    }

    #[test]
    fn shows_the_short_sha_of_a_detached_head() {
        let tip = Tip::Detached {
            sha: CommitSha::new(SHA).unwrap(),
        };
        let state = branch_button_state(&tip, &[], None).unwrap();
        assert_eq!(state.title, "On 0123456");
        assert_eq!(state.description, "Detached HEAD");
        assert_eq!(state.tooltip, "Currently on a detached HEAD");
        assert_eq!(state.icon, BranchButtonIcon::Commit);
    }

    #[test]
    fn an_unborn_branch_opens_only_when_other_branches_exist() {
        let tip = Tip::Unborn {
            reference: "main".to_owned(),
        };
        let alone = branch_button_state(&tip, &[], None).unwrap();
        assert_eq!(alone.title, "main");
        assert_eq!(alone.tooltip, "Current branch is main");
        assert_eq!(alone.foldout, FoldoutAccess::Blocked);
        let fork_only = [branch("github-desktop-fork/main", BranchKind::Remote)];
        let blocked = branch_button_state(&tip, &fork_only, None).unwrap();
        assert_eq!(blocked.foldout, FoldoutAccess::Blocked);
        let others = [branch("origin/main", BranchKind::Remote)];
        let open = branch_button_state(&tip, &others, None).unwrap();
        assert_eq!(open.foldout, FoldoutAccess::CanOpen);
    }

    #[test]
    fn reports_checkout_progress() {
        let tip = Tip::Valid(branch("main", BranchKind::Local));
        let mut progress = CheckoutProgress {
            step: ProgressStep::default(),
            target: "feature/toolbar".to_owned(),
        };
        let starting = branch_button_state(&tip, &[], Some(&progress)).unwrap();
        assert_eq!(starting.title, "feature/toolbar");
        assert_eq!(starting.description, "Switching to branch");
        assert_eq!(starting.tooltip, "Checking out feature/toolbar");
        assert_eq!(starting.icon, BranchButtonIcon::Sync);
        assert_eq!(starting.foldout, FoldoutAccess::Blocked);
        assert_eq!(starting.progress, Some(0.0));

        progress.step = ProgressStep {
            value: 0.426,
            title: Some("Checking out branch feature/toolbar".to_owned()),
            description: Some("Checking out files: 43% (3/7)".to_owned()),
        };
        let running = branch_button_state(&tip, &[], Some(&progress)).unwrap();
        assert_eq!(running.description, "Checking out files: 43% (3/7) (43%)");
        assert_eq!(running.progress, Some(0.426));
    }
}
