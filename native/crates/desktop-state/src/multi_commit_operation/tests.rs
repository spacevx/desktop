use desktop_git::MergeMethod;
use desktop_models::{Branch, BranchKind, BranchName, CommitSha};

use super::{
    ChooseBranchStep, ConflictsStep, MultiCommitOperationKind, MultiCommitOperationState,
    OperationDetail, OperationStep,
};

const SHA: &str = "0123456789abcdef0123456789abcdef01234567";

fn branch(name: &str) -> Branch {
    Branch {
        name: BranchName::new(name).unwrap(),
        upstream: None,
        tip: CommitSha::new(SHA).unwrap(),
        kind: BranchKind::Local,
        reference: format!("refs/heads/{name}"),
    }
}

fn choose(current: &str, default: Option<&str>, initial: Option<&str>) -> ChooseBranchStep {
    ChooseBranchStep {
        default_branch: default.map(branch),
        current_branch: branch(current),
        all_branches: Vec::new(),
        recent_branches: Vec::new(),
        initial_branch: initial.map(branch),
    }
}

fn merge_state() -> MultiCommitOperationState {
    MultiCommitOperationState::new(
        OperationDetail::Merge {
            method: MergeMethod::MergeCommit,
            source_branch: None,
        },
        Some(branch("main")),
        None,
    )
}

#[test]
fn labels_every_kind() {
    let kinds = [
        MultiCommitOperationKind::Rebase,
        MultiCommitOperationKind::CherryPick,
        MultiCommitOperationKind::Squash,
        MultiCommitOperationKind::Merge,
        MultiCommitOperationKind::Reorder,
    ];
    let labels: Vec<&str> = kinds.iter().map(|kind| kind.label()).collect();
    assert_eq!(
        labels,
        ["Rebase", "Cherry-pick", "Squash", "Merge", "Reorder"]
    );
    let merge = MultiCommitOperationKind::Merge;
    assert_eq!(merge.conflicts_title(), "Resolve conflicts before Merge");
    assert_eq!(merge.continue_label(), "Continue merge");
    assert_eq!(merge.abort_label(), "Abort merge");
    assert_eq!(merge.confirm_abort_title(), "Confirm abort merge");
    assert_eq!(
        MultiCommitOperationKind::CherryPick.confirm_abort_question(),
        "Are you sure you want to abort this cherry-pick?"
    );
}

#[test]
fn derives_the_kind_from_the_detail() {
    let state = merge_state();
    assert_eq!(state.kind(), MultiCommitOperationKind::Merge);
    assert_eq!(state.detail.merge_method(), Some(MergeMethod::MergeCommit));
    let reorder = OperationDetail::Reorder {
        plan: Box::default(),
        current_tip: None,
    };
    assert_eq!(reorder.kind(), MultiCommitOperationKind::Reorder);
    assert_eq!(reorder.merge_method(), None);
}

#[test]
fn starts_on_the_progress_step() {
    let state = merge_state();
    assert_eq!(state.step, OperationStep::ShowProgress);
    assert!(!state.has_user_resolved_conflicts());
    assert!(state.is_user_starting(true));
    assert!(!state.is_user_starting(false));
}

#[test]
fn recognizes_the_conflicts_flow() {
    let mut state = merge_state();
    state.step = OperationStep::ShowConflicts(ConflictsStep::default());
    assert!(state.is_conflicts_flow(true));
    assert!(!state.is_conflicts_flow(false));
    state.step = OperationStep::ConfirmAbort(ConflictsStep::default());
    assert!(state.is_conflicts_flow(true));
    state.step = OperationStep::HideConflicts(ConflictsStep::default());
    assert!(!state.is_conflicts_flow(true));
    assert!(state.step.conflicts().is_some());
}

#[test]
fn selects_the_initial_branch_then_the_default_branch() {
    let step = choose("feature", Some("main"), Some("other"));
    assert_eq!(step.initial_selection().unwrap().name.as_str(), "other");
    let step = choose("feature", Some("main"), None);
    assert_eq!(step.initial_selection().unwrap().name.as_str(), "main");
    let step = choose("main", Some("main"), None);
    assert_eq!(step.initial_selection(), None);
}
