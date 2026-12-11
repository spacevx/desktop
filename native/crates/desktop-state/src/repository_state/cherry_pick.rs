mod finish;
mod resume;
mod undo;

use std::time::Duration;

use async_channel::Receiver;
use desktop_models::{Branch, CommitOneLine, MultiCommitOperationProgress};
use gpui_kit::{AppContext, Context};

use super::{RepositoryEvent, RepositoryState};
use crate::{
    BranchCreation, CherryPickBranchOutcome, CherryPickRequest, CherryPickRetry, CherryPickRun,
    CherryPickTargetOrigin, ChooseBranchStep, CreateBranchStep, OperationDetail, OperationPopup,
    OperationStep, Popup, RetryAction, checkout_and_cherry_pick, create_branch_for_cherry_pick,
    initial_cherry_pick_progress, one_line,
};

const PROGRESS_DELAY: Duration = Duration::from_millis(500);

impl RepositoryState {
    pub const fn operation_progress(&self) -> Option<&MultiCommitOperationProgress> {
        self.operation.progress.as_ref()
    }

    pub fn set_operation_progress(
        &mut self,
        progress: MultiCommitOperationProgress,
        cx: &mut Context<'_, Self>,
    ) {
        if self.operation.state.is_some() {
            self.operation.progress = Some(progress);
            cx.notify();
        }
    }

    pub fn selected_commits_to_cherry_pick(&self) -> Vec<CommitOneLine> {
        let history = self.history();
        history
            .ordered_selection()
            .iter()
            .filter_map(|sha| history.commit(sha))
            .map(|commit| one_line(commit))
            .collect()
    }

    pub fn start_cherry_pick_flow(
        &mut self,
        commits: Vec<CommitOneLine>,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(current) = self.valid_branch().cloned() else {
            log::error!("The tip is not valid, which is required to start the cherry-pick flow");
            return;
        };
        if commits.is_empty() {
            return;
        }
        let detail = OperationDetail::CherryPick {
            source_branch: Some(current.clone()),
            commits,
            target_origin: CherryPickTargetOrigin::Existing,
        };
        self.initialize_operation(detail, None, cx);
        let step = ChooseBranchStep {
            default_branch: self.default_branch.clone(),
            current_branch: current,
            all_branches: self.branches.clone(),
            recent_branches: Vec::new(),
            initial_branch: None,
        };
        self.set_operation_step(OperationStep::ChooseBranch(Box::new(step)), cx);
        Self::show_operation_popup(cx);
    }

    pub fn start_cherry_pick_with_branch(
        &mut self,
        target_branch: Branch,
        commits: Vec<CommitOneLine>,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(current) = self.valid_branch().cloned() else {
            log::error!("The tip is not valid, which is required to start the cherry-pick flow");
            return;
        };
        let request = CherryPickRequest {
            commits,
            source_branch: Some(current),
        };
        self.end_operation(cx);
        self.cherry_pick(target_branch, request, CherryPickTargetOrigin::Existing, cx);
    }

    pub fn cherry_pick_onto_branch(&mut self, target_branch: Branch, cx: &mut Context<'_, Self>) {
        let Some(request) = self.cherry_pick_request() else {
            self.end_operation_flow(cx);
            return;
        };
        self.cherry_pick(target_branch, request, CherryPickTargetOrigin::Existing, cx);
    }

    pub fn show_cherry_pick_create_branch(
        &mut self,
        initial_name: String,
        cx: &mut Context<'_, Self>,
    ) {
        if self.valid_branch().is_none() || self.cherry_pick_request().is_none() {
            log::error!("Tip is in unknown state. Cherry-pick aborted.");
            self.end_operation_flow(cx);
            return;
        }
        self.set_target_origin(CherryPickTargetOrigin::Created);
        let step = CreateBranchStep { initial_name };
        self.set_operation_step(OperationStep::CreateBranch(step), cx);
    }

    pub fn create_branch_and_cherry_pick(
        &mut self,
        creation: BranchCreation,
        cx: &mut Context<'_, Self>,
    ) {
        match self.cherry_pick_request() {
            Some(request) => self.create_branch_then_cherry_pick(creation, request, cx),
            None => self.end_operation_flow(cx),
        }
    }

    fn cherry_pick_request(&self) -> Option<CherryPickRequest> {
        match &self.operation.state.as_ref()?.detail {
            OperationDetail::CherryPick {
                source_branch,
                commits,
                ..
            } => Some(CherryPickRequest {
                commits: commits.clone(),
                source_branch: source_branch.clone(),
            }),
            OperationDetail::Rebase { .. }
            | OperationDetail::Squash { .. }
            | OperationDetail::Reorder { .. }
            | OperationDetail::Merge { .. } => None,
        }
    }

    fn set_target_origin(&mut self, origin: CherryPickTargetOrigin) {
        if let Some(state) = &mut self.operation.state
            && let OperationDetail::CherryPick { target_origin, .. } = &mut state.detail
        {
            *target_origin = origin;
        }
    }

    fn set_cherry_pick_target(
        &mut self,
        target_branch: &Branch,
        request: &CherryPickRequest,
        origin: CherryPickTargetOrigin,
        cx: &mut Context<'_, Self>,
    ) {
        if let Some(state) = &mut self.operation.state {
            state.original_branch_tip = Some(target_branch.tip.clone());
            state.target_branch = Some(target_branch.clone());
        } else {
            let detail = OperationDetail::CherryPick {
                source_branch: request.source_branch.clone(),
                commits: request.commits.clone(),
                target_origin: origin,
            };
            self.initialize_operation(detail, Some(target_branch.clone()), cx);
            Self::show_operation_popup(cx);
        }
        self.set_target_origin(origin);
    }

    pub(super) fn show_local_changes(
        &mut self,
        files: Vec<String>,
        retry: CherryPickRetry,
        cx: &mut Context<'_, Self>,
    ) {
        self.end_operation_flow(cx);
        let retry = RetryAction::CherryPick(Box::new(retry));
        let popup = OperationPopup::LocalChangesOverwritten { retry, files };
        cx.emit(RepositoryEvent::ShowPopup(Box::new(Popup::Operation(
            Box::new(popup),
        ))));
    }

    fn cherry_pick(
        &mut self,
        target_branch: Branch,
        request: CherryPickRequest,
        origin: CherryPickTargetOrigin,
        cx: &mut Context<'_, Self>,
    ) {
        self.set_cherry_pick_target(&target_branch, &request, origin, cx);
        self.operation.progress = Some(initial_cherry_pick_progress(&request.commits));
        self.set_operation_step(OperationStep::ShowProgress, cx);
        let run = CherryPickRun {
            target_branch,
            commits: request.commits.clone(),
            current_remote: self.current_remote.clone(),
        };
        let git = self.services.git.clone();
        let repository = self.repository.clone();
        let (sender, receiver) = async_channel::unbounded();
        Self::follow_operation_progress(receiver, cx);
        let timer = cx.background_executor().timer(PROGRESS_DELAY);
        self.operation.task = Some(cx.spawn(async move |this, cx| {
            timer.await;
            let work = cx.background_spawn(async move {
                checkout_and_cherry_pick(&git, &repository, run, sender).await
            });
            let outcome = work.await;
            this.update(cx, |this, cx| this.finish_cherry_pick(outcome, request, cx))
                .ok();
        }));
    }

    fn create_branch_then_cherry_pick(
        &mut self,
        creation: BranchCreation,
        request: CherryPickRequest,
        cx: &mut Context<'_, Self>,
    ) {
        let git = self.services.git.clone();
        let repository = self.repository.clone();
        let retry = CherryPickRetry::CreateBranch {
            creation: creation.clone(),
            request: request.clone(),
        };
        let work = cx.background_spawn(async move {
            create_branch_for_cherry_pick(&git, &repository, &creation).await
        });
        self.operation.task = Some(cx.spawn(async move |this, cx| {
            let created = work.await;
            this.update(cx, |this, cx| match created {
                Ok(CherryPickBranchOutcome::Created(branch)) => {
                    this.cherry_pick(branch, request, CherryPickTargetOrigin::Created, cx);
                }
                Ok(CherryPickBranchOutcome::LocalChanges(files)) => {
                    this.show_local_changes(files, retry, cx);
                }
                Ok(CherryPickBranchOutcome::Missing) => {
                    log::error!("Unable to create branch for cherry-pick operation");
                    this.end_operation_flow(cx);
                    this.refresh(cx);
                }
                Err(error) => {
                    Self::report(error, cx);
                    this.end_operation_flow(cx);
                    this.refresh(cx);
                }
            })
            .ok();
        }));
    }

    fn follow_operation_progress(
        receiver: Receiver<MultiCommitOperationProgress>,
        cx: &mut Context<'_, Self>,
    ) {
        cx.spawn(async move |this, cx| {
            while let Ok(progress) = receiver.recv().await {
                let updated = this.update(cx, |this, cx| {
                    if this.operation.state.is_some() {
                        this.operation.progress = Some(progress);
                        cx.notify();
                    }
                });
                if updated.is_err() {
                    break;
                }
            }
        })
        .detach();
    }
}
