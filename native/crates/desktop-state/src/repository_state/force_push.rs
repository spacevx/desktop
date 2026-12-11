use desktop_git::ForcePush;
use desktop_models::CommitSha;
use gpui_kit::Context;

use super::RepositoryState;
use crate::{
    ConflictKind, ForcePushBranchState, ForcePushBranches, NetworkOperation, Tip,
    force_push_branch_state,
};

#[derive(Default)]
pub(super) struct ForcePushSlot {
    branches: ForcePushBranches,
}

impl RepositoryState {
    pub fn force_push_branch_state(&self) -> ForcePushBranchState {
        force_push_branch_state(&self.tip, self.ahead_behind, &self.force_push.branches)
    }

    pub fn is_rebase_in_progress(&self) -> bool {
        self.rebase_target_branch().is_some()
    }

    pub fn rebase_target_branch(&self) -> Option<&str> {
        match &self.conflict_state()?.kind {
            ConflictKind::Rebase { target_branch, .. } => Some(target_branch),
            ConflictKind::Merge { .. } | ConflictKind::CherryPick { .. } => None,
        }
    }

    pub(super) fn add_branch_to_force_push_list(
        &mut self,
        branch_name: &str,
        tip: CommitSha,
        before_change: &CommitSha,
        cx: &mut Context<'_, Self>,
    ) {
        if *before_change == tip {
            return;
        }
        self.force_push.branches.insert(branch_name.to_owned(), tip);
        cx.notify();
    }

    pub fn force_push(&mut self, cx: &mut Context<'_, Self>) {
        if let Tip::Valid(branch) = &self.tip {
            self.force_push.branches.remove(branch.name.as_str());
        }
        self.start_network_operation(NetworkOperation::Push, ForcePush::WithLease, cx);
    }
}
