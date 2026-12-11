use gpui_kit::{AppContext, Context};

use super::super::{RepositoryState, operation::OperationEvent};
use crate::{
    Banner, CherryPickBanner, CherryPickTargetOrigin, CherryPickUndo, CherryPickUndoOutcome,
    CherryPickUndoRequest, undo_cherry_pick,
};

impl RepositoryState {
    fn undo_request(&self, undo: CherryPickUndo) -> Option<CherryPickUndoRequest> {
        if !self.changes.working_directory().files().is_empty() {
            log::error!(
                "Could not undo the cherry-pick. This would delete the local changes that exist on the branch."
            );
            return None;
        }
        let Some(target_branch) = self
            .valid_branch()
            .filter(|branch| branch.name.as_str() == undo.branch_name)
            .cloned()
        else {
            log::error!(
                "Could not undo the cherry-pick. User no longer on branch the cherry-pick occurred on."
            );
            return None;
        };
        let checkout_after_delete = match undo.target_origin {
            CherryPickTargetOrigin::Created => undo.source_branch.clone(),
            CherryPickTargetOrigin::Existing => None,
        };
        Some(CherryPickUndoRequest {
            undo,
            target_branch,
            checkout_after_delete,
            current_remote: self.current_remote.clone(),
            remotes: self.remotes.clone(),
        })
    }

    pub fn undo_cherry_pick(&mut self, undo: CherryPickUndo, cx: &mut Context<'_, Self>) {
        let target_branch_name = undo.branch_name.clone();
        let count = undo.count;
        let Some(request) = self.undo_request(undo) else {
            return;
        };
        let git = self.services.git.clone();
        let repository = self.repository.clone();
        let work =
            cx.background_spawn(async move { undo_cherry_pick(&git, &repository, request).await });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |this, cx| {
                match result {
                    Ok(CherryPickUndoOutcome::CommitsRemoved) => {
                        let banner = CherryPickBanner::Undone {
                            target_branch_name,
                            count,
                        };
                        let banner = Banner::CherryPick(banner);
                        Self::emit_operation(OperationEvent::ShowBanner(banner), cx);
                    }
                    Ok(CherryPickUndoOutcome::BranchDeleted) => {}
                    Err(error) => Self::report(error, cx),
                }
                this.refresh(cx);
            })
            .ok();
        })
        .detach();
    }
}
