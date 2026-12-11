use desktop_git::{CherryPickResult, GitError};
use desktop_models::Branch;
use gpui_kit::{AppContext, Context};

use super::super::{RepositoryState, operation::OperationEvent};
use crate::{
    Banner, CherryPickBanner, CherryPickOutcome, CherryPickRequest, CherryPickRetry,
    CherryPickTargetOrigin, CherryPickUndo, OperationDetail, clear_cherry_picking_head,
};

impl RepositoryState {
    pub(crate) fn retry_cherry_pick(&mut self, retry: CherryPickRetry, cx: &mut Context<'_, Self>) {
        match retry {
            CherryPickRetry::OntoBranch {
                target_branch,
                request,
            } => {
                self.end_operation(cx);
                self.cherry_pick(target_branch, request, CherryPickTargetOrigin::Existing, cx);
            }
            CherryPickRetry::CreateBranch { creation, request } => {
                self.end_operation(cx);
                self.create_branch_then_cherry_pick(creation, request, cx);
            }
        }
    }

    pub(super) fn finish_cherry_pick(
        &mut self,
        outcome: CherryPickOutcome,
        request: CherryPickRequest,
        cx: &mut Context<'_, Self>,
    ) {
        match outcome {
            CherryPickOutcome::LocalChanges(files) => match self.cherry_pick_target() {
                Some(target_branch) => {
                    let retry = CherryPickRetry::OntoBranch {
                        target_branch,
                        request,
                    };
                    self.show_local_changes(files, retry, cx);
                }
                None => self.end_operation_flow(cx),
            },
            CherryPickOutcome::CheckoutFailed(error) => {
                if let Some(error) = error {
                    Self::report(error, cx);
                }
                self.end_operation_flow(cx);
                self.refresh(cx);
            }
            CherryPickOutcome::Picked {
                target_branch_name,
                result,
            } => self.process_cherry_pick_result(result, target_branch_name, request, cx),
        }
    }

    pub(super) fn process_cherry_pick_result(
        &mut self,
        result: Result<CherryPickResult, GitError>,
        target_branch_name: String,
        request: CherryPickRequest,
        cx: &mut Context<'_, Self>,
    ) {
        match result {
            Ok(CherryPickResult::CompletedWithoutError) => {
                self.complete_cherry_pick(target_branch_name, &request, cx);
            }
            Ok(CherryPickResult::ConflictsEncountered) => self.refresh(cx),
            Ok(CherryPickResult::UnableToStart) => {
                self.end_operation_flow(cx);
                self.refresh(cx);
            }
            Ok(CherryPickResult::OutstandingFilesNotStaged) => {
                self.clear_cherry_pick_head(request.source_branch, cx);
            }
            Err(error) => {
                Self::report(error, cx);
                self.clear_cherry_pick_head(request.source_branch, cx);
            }
        }
    }

    fn cherry_pick_target(&self) -> Option<Branch> {
        self.operation.state.as_ref()?.target_branch.clone()
    }

    fn cherry_pick_undo(&self, target_branch_name: &str, count: usize) -> Option<CherryPickUndo> {
        let state = self.operation.state.as_ref()?;
        let undo_sha = state.original_branch_tip.clone()?;
        let OperationDetail::CherryPick {
            source_branch,
            target_origin,
            ..
        } = &state.detail
        else {
            return None;
        };
        Some(CherryPickUndo {
            undo_sha,
            branch_name: target_branch_name.to_owned(),
            target_origin: *target_origin,
            source_branch: source_branch.clone(),
            count,
        })
    }

    fn complete_cherry_pick(
        &mut self,
        target_branch_name: String,
        request: &CherryPickRequest,
        cx: &mut Context<'_, Self>,
    ) {
        let count = request.commits.len();
        let undo = self
            .cherry_pick_undo(&target_branch_name, count)
            .map(Box::new);
        let banner = CherryPickBanner::Successful {
            target_branch_name,
            count,
            undo,
        };
        Self::emit_operation(OperationEvent::ShowBanner(Banner::CherryPick(banner)), cx);
        self.end_operation_flow(cx);
        self.refresh(cx);
    }

    fn clear_cherry_pick_head(
        &mut self,
        source_branch: Option<Branch>,
        cx: &mut Context<'_, Self>,
    ) {
        let git = self.services.git.clone();
        let repository = self.repository.clone();
        let remote = self.current_remote.clone();
        let work = cx.background_spawn(async move {
            clear_cherry_picking_head(&git, &repository, source_branch.as_ref(), remote.as_ref())
                .await
        });
        self.end_operation_flow(cx);
        cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |this, cx| {
                if let Err(error) = result {
                    Self::report(error, cx);
                }
                this.refresh(cx);
            })
            .ok();
        })
        .detach();
    }
}
