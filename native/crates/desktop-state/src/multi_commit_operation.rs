use desktop_git::MergeMethod;
use desktop_models::{Branch, CommitOneLine, CommitSha};

use crate::{CherryPickTargetOrigin, ReorderPlan, SquashPlan};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MultiCommitOperationKind {
    Rebase,
    CherryPick,
    Squash,
    Merge,
    Reorder,
}

impl MultiCommitOperationKind {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Rebase => "Rebase",
            Self::CherryPick => "Cherry-pick",
            Self::Squash => "Squash",
            Self::Merge => "Merge",
            Self::Reorder => "Reorder",
        }
    }

    pub const fn lowercase_label(self) -> &'static str {
        match self {
            Self::Rebase => "rebase",
            Self::CherryPick => "cherry-pick",
            Self::Squash => "squash",
            Self::Merge => "merge",
            Self::Reorder => "reorder",
        }
    }

    pub fn conflicts_title(self) -> String {
        format!("Resolve conflicts before {}", self.label())
    }

    pub fn continue_label(self) -> String {
        format!("Continue {}", self.lowercase_label())
    }

    pub fn abort_label(self) -> String {
        format!("Abort {}", self.lowercase_label())
    }

    pub fn confirm_abort_title(self) -> String {
        format!("Confirm abort {}", self.lowercase_label())
    }

    pub fn confirm_abort_question(self) -> String {
        format!(
            "Are you sure you want to abort this {}?",
            self.lowercase_label()
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OperationDetail {
    Rebase {
        source_branch: Option<Branch>,
        commits: Vec<CommitOneLine>,
        current_tip: Option<CommitSha>,
    },
    CherryPick {
        source_branch: Option<Branch>,
        commits: Vec<CommitOneLine>,
        target_origin: CherryPickTargetOrigin,
    },
    Squash {
        plan: Box<SquashPlan>,
        current_tip: Option<CommitSha>,
    },
    Reorder {
        plan: Box<ReorderPlan>,
        current_tip: Option<CommitSha>,
    },
    Merge {
        method: MergeMethod,
        source_branch: Option<Branch>,
    },
}

impl OperationDetail {
    pub const fn kind(&self) -> MultiCommitOperationKind {
        match self {
            Self::Rebase { .. } => MultiCommitOperationKind::Rebase,
            Self::CherryPick { .. } => MultiCommitOperationKind::CherryPick,
            Self::Squash { .. } => MultiCommitOperationKind::Squash,
            Self::Reorder { .. } => MultiCommitOperationKind::Reorder,
            Self::Merge { .. } => MultiCommitOperationKind::Merge,
        }
    }

    pub const fn source_branch(&self) -> Option<&Branch> {
        match self {
            Self::Rebase { source_branch, .. }
            | Self::CherryPick { source_branch, .. }
            | Self::Merge { source_branch, .. } => source_branch.as_ref(),
            Self::Squash { .. } | Self::Reorder { .. } => None,
        }
    }

    pub const fn merge_method(&self) -> Option<MergeMethod> {
        match self {
            Self::Merge { method, .. } => Some(*method),
            Self::Rebase { .. }
            | Self::CherryPick { .. }
            | Self::Squash { .. }
            | Self::Reorder { .. } => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChooseBranchStep {
    pub default_branch: Option<Branch>,
    pub current_branch: Branch,
    pub all_branches: Vec<Branch>,
    pub recent_branches: Vec<Branch>,
    pub initial_branch: Option<Branch>,
}

impl ChooseBranchStep {
    pub fn initial_selection(&self) -> Option<&Branch> {
        if let Some(initial) = &self.initial_branch {
            return Some(initial);
        }
        self.default_branch
            .as_ref()
            .filter(|default| default.name != self.current_branch.name)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ConflictsStep {
    pub our_branch: Option<String>,
    pub their_branch: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CreateBranchStep {
    pub initial_name: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OperationStep {
    ChooseBranch(Box<ChooseBranchStep>),
    CreateBranch(CreateBranchStep),
    WarnForcePush,
    ShowProgress,
    ShowConflicts(ConflictsStep),
    HideConflicts(ConflictsStep),
    ConfirmAbort(ConflictsStep),
}

impl OperationStep {
    pub const fn is_conflicts_step(&self) -> bool {
        matches!(self, Self::ShowConflicts(_) | Self::ConfirmAbort(_))
    }

    pub const fn is_starting_step(&self) -> bool {
        matches!(
            self,
            Self::ChooseBranch(_)
                | Self::CreateBranch(_)
                | Self::WarnForcePush
                | Self::ShowProgress
        )
    }

    pub const fn conflicts(&self) -> Option<&ConflictsStep> {
        match self {
            Self::ShowConflicts(step) | Self::HideConflicts(step) | Self::ConfirmAbort(step) => {
                Some(step)
            }
            Self::ChooseBranch(_)
            | Self::CreateBranch(_)
            | Self::WarnForcePush
            | Self::ShowProgress => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ConflictResolutionHistory {
    #[default]
    Untouched,
    Resolved,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MultiCommitOperationState {
    pub step: OperationStep,
    pub detail: OperationDetail,
    pub resolution_history: ConflictResolutionHistory,
    pub original_branch_tip: Option<CommitSha>,
    pub target_branch: Option<Branch>,
}

impl MultiCommitOperationState {
    pub const fn new(
        detail: OperationDetail,
        target_branch: Option<Branch>,
        original_branch_tip: Option<CommitSha>,
    ) -> Self {
        Self {
            step: OperationStep::ShowProgress,
            detail,
            resolution_history: ConflictResolutionHistory::Untouched,
            original_branch_tip,
            target_branch,
        }
    }

    pub const fn kind(&self) -> MultiCommitOperationKind {
        self.detail.kind()
    }

    pub const fn is_conflicts_flow(&self, is_popup_open: bool) -> bool {
        is_popup_open && self.step.is_conflicts_step()
    }

    pub const fn is_user_starting(&self, is_popup_current: bool) -> bool {
        is_popup_current && self.step.is_starting_step()
    }

    pub const fn has_user_resolved_conflicts(&self) -> bool {
        matches!(self.resolution_history, ConflictResolutionHistory::Resolved)
    }
}

#[cfg(test)]
mod tests;
