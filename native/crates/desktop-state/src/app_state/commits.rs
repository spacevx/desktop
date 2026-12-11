use desktop_models::{Commit, CommitOneLine};
use gpui_kit::{Context, Entity};

use super::AppState;
use crate::{
    CommitLocation, CommitPopup, CommitRequestDecision, ForcePushOperation, Popup, RepositoryState,
    amend_decision, checkout_commit_decision, reset_decision, undo_decision,
};

impl AppState {
    fn show_commit_popup(&mut self, popup: CommitPopup, cx: &mut Context<'_, Self>) {
        self.show_popup(Popup::Commit(Box::new(popup)), cx);
    }

    pub fn request_undo_commit(
        &mut self,
        repository: &Entity<RepositoryState>,
        commit: Commit,
        cx: &mut Context<'_, Self>,
    ) {
        let working_directory = repository.read(cx).working_directory();
        let is_confirming = self.confirmations.commit_operations.undo_commit;
        match undo_decision(&commit, working_directory, is_confirming) {
            CommitRequestDecision::Confirm => {
                let popup = CommitPopup::WarnLocalChangesBeforeUndo {
                    commit: Box::new(commit),
                    working_directory,
                };
                self.show_commit_popup(popup, cx);
            }
            CommitRequestDecision::Proceed => repository
                .update(cx, |repository, cx| repository.undo_commit(commit, cx))
                .detach(),
        }
    }

    pub fn request_reset_to_commit(
        &mut self,
        repository: &Entity<RepositoryState>,
        commit: Commit,
        cx: &mut Context<'_, Self>,
    ) {
        match reset_decision(repository.read(cx).working_directory()) {
            CommitRequestDecision::Confirm => {
                let commit = Box::new(commit);
                self.show_commit_popup(CommitPopup::WarningBeforeReset { commit }, cx);
            }
            CommitRequestDecision::Proceed => repository
                .update(cx, |repository, cx| repository.reset_to_commit(commit, cx))
                .detach(),
        }
    }

    pub fn request_checkout_commit(
        &mut self,
        repository: &Entity<RepositoryState>,
        commit: CommitOneLine,
        cx: &mut Context<'_, Self>,
    ) {
        match checkout_commit_decision(self.confirmations.commit_operations.checkout_commit) {
            CommitRequestDecision::Confirm => {
                self.show_commit_popup(CommitPopup::ConfirmCheckoutCommit { commit }, cx);
            }
            CommitRequestDecision::Proceed => repository
                .update(cx, |repository, cx| repository.checkout_commit(commit, cx))
                .detach(),
        }
    }

    pub fn request_amend_commit(
        &mut self,
        repository: &Entity<RepositoryState>,
        commit: Commit,
        location: CommitLocation,
        cx: &mut Context<'_, Self>,
    ) {
        let tip = repository.read(cx).tip();
        let is_confirming = self.confirmations.commit_operations.force_push;
        match amend_decision(location, tip, is_confirming) {
            CommitRequestDecision::Confirm => {
                let operation = ForcePushOperation::Amend(Box::new(commit));
                self.show_commit_popup(CommitPopup::WarnForcePush(operation), cx);
            }
            CommitRequestDecision::Proceed => {
                repository.update(cx, |repository, cx| repository.start_amending(commit, cx));
            }
        }
    }
}
