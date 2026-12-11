use desktop_git::get_cherry_pick_snapshot;
use desktop_models::Branch;
use gpui_kit::{AppContext, Context};

use super::super::{RepositoryState, operation::OperationEvent};
use super::PROGRESS_DELAY;
use crate::{
    CherryPickTargetOrigin, ConflictKind, MultiCommitOperationState, OperationDetail,
    OperationStep, abort_cherry_pick_and_return, continue_cherry_pick_with_progress,
};

impl RepositoryState {
    pub(crate) fn continue_cherry_pick_operation(&mut self, cx: &mut Context<'_, Self>) {
        let target_branch_name = match self.operation.conflict.as_ref().map(|state| &state.kind) {
            Some(ConflictKind::CherryPick { target_branch_name }) => target_branch_name.clone(),
            Some(ConflictKind::Merge { .. } | ConflictKind::Rebase { .. }) | None => {
                log::error!("Conflict state missing, unable to continue the cherry-pick");
                self.end_operation_flow(cx);
                return;
            }
        };
        let Some(request) = self.cherry_pick_request() else {
            self.end_operation_flow(cx);
            return;
        };
        self.set_operation_step(OperationStep::ShowProgress, cx);
        let files = self.changes.working_directory().files().to_vec();
        let resolutions = self.conflict_resolutions();
        let git = self.services.git.clone();
        let repository = self.repository.clone();
        let (sender, receiver) = async_channel::unbounded();
        Self::follow_operation_progress(receiver, cx);
        let timer = cx.background_executor().timer(PROGRESS_DELAY);
        self.operation.task = Some(cx.spawn(async move |this, cx| {
            timer.await;
            let work = cx.background_spawn(async move {
                continue_cherry_pick_with_progress(&git, &repository, &files, &resolutions, sender)
                    .await
            });
            let result = work.await;
            this.update(cx, |this, cx| {
                this.process_cherry_pick_result(result, target_branch_name, request, cx);
            })
            .ok();
        }));
    }

    pub(crate) fn abort_cherry_pick_operation(
        &mut self,
        source_branch: Option<Branch>,
        cx: &mut Context<'_, Self>,
    ) {
        let git = self.services.git.clone();
        let repository = self.repository.clone();
        let remote = self.current_remote.clone();
        let work = cx.background_spawn(async move {
            abort_cherry_pick_and_return(&git, &repository, source_branch.as_ref(), remote.as_ref())
                .await
        });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |this, cx| {
                if let Err(error) = result {
                    Self::report(error, cx);
                }
                this.end_operation(cx);
                this.refresh(cx);
            })
            .ok();
        })
        .detach();
    }

    pub(crate) fn initialize_cherry_pick_from_conflicts(&mut self, cx: &mut Context<'_, Self>) {
        let git = self.services.git.clone();
        let repository = self.repository.clone();
        let load =
            cx.background_spawn(async move { get_cherry_pick_snapshot(&git, &repository).await });
        self.operation.task = Some(cx.spawn(async move |this, cx| {
            let snapshot = match load.await {
                Ok(Some(snapshot)) => snapshot,
                Ok(None) => {
                    log::error!("Unable to initialize the cherry-pick: no snapshot was found");
                    return;
                }
                Err(error) => {
                    log::error!("Unable to read the cherry-pick snapshot: {error}");
                    return;
                }
            };
            this.update(cx, |this, cx| {
                if this.operation.state.is_some() || this.operation.conflict.is_none() {
                    return;
                }
                let detail = OperationDetail::CherryPick {
                    source_branch: None,
                    commits: snapshot.commits,
                    target_origin: CherryPickTargetOrigin::Existing,
                };
                let target_branch = this.valid_branch().cloned();
                let mut state = MultiCommitOperationState::new(detail, target_branch, None);
                state.original_branch_tip = snapshot.target_branch_undo_sha;
                this.operation.state = Some(state);
                this.operation.progress = Some(snapshot.progress);
                Self::emit_operation(OperationEvent::ConflictsFound, cx);
                cx.notify();
            })
            .ok();
        }));
    }
}
