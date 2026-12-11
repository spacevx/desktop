use desktop_models::CommitContext;
use gpui_kit::{AppContext, Context};

use super::RepositoryState;
use crate::{
    AutomaticPushContext, PartialSelections, StateError, branch_to_push_after_commit,
    load_snapshot, verify_branch_to_push,
};

impl RepositoryState {
    pub(super) fn branch_to_push_after(&self, commit: &CommitContext) -> Option<String> {
        branch_to_push_after_commit(AutomaticPushContext {
            options: self.commit_options,
            commit,
            tip: &self.tip,
            is_push_allowed: self.is_ordinary_commit() && self.multi_commit_operation().is_none(),
        })
    }

    pub(super) fn refresh_after_commit(
        &mut self,
        branch_to_push: Option<String>,
        cx: &mut Context<'_, Self>,
    ) {
        self.commit_options = self.commit_options.after_commit();
        let Some(branch) = branch_to_push else {
            self.refresh_with(PartialSelections::Clear, cx);
            return;
        };
        let git = self.services.git.clone();
        let repository = self.repository.clone();
        let load = cx.background_spawn(async move { load_snapshot(&git, &repository).await });
        cx.spawn(async move |this, cx| {
            let result = load.await;
            this.update(cx, |this, cx| {
                let is_loaded = result.is_ok();
                this.finish_refresh(result, PartialSelections::Clear, cx);
                if is_loaded {
                    this.push_committed_branch(&branch, cx);
                }
            })
            .ok();
        })
        .detach();
    }

    fn push_committed_branch(&mut self, branch: &str, cx: &mut Context<'_, Self>) {
        match verify_branch_to_push(&self.tip, branch) {
            Ok(()) => self.push(cx),
            Err(message) => Self::report(StateError::Message(message.to_owned()), cx),
        }
    }
}
