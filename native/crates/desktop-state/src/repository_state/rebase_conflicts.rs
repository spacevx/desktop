use std::time::Duration;

use desktop_git::{
    GitErrorKind, RebaseResult, abort_rebase, continue_rebase, get_commit, get_rebase_snapshot,
};
use desktop_models::{Branch, BranchKind, BranchName};
use gpui_kit::{AppContext, Context};

use super::{
    RepositoryState,
    operation::OperationEvent,
    rebase::{RebaseOutcome, progress_channel},
};
use crate::{ConflictKind, NetworkOperation, OperationDetail, OperationStep, StateError};

const PROGRESS_DISPLAY_DELAY: Duration = Duration::from_millis(500);
const HEAD: &str = "HEAD";
const LOCAL_BRANCH_PREFIX: &str = "refs/heads/";

struct RebaseConflictTips {
    target_branch: String,
    original_branch_tip: desktop_models::CommitSha,
    base_branch_tip: desktop_models::CommitSha,
}

impl RepositoryState {
    fn rebase_conflict_tips(&self) -> Option<RebaseConflictTips> {
        match &self.operation.conflict.as_ref()?.kind {
            ConflictKind::Rebase {
                target_branch,
                original_branch_tip,
                base_branch_tip,
                ..
            } => Some(RebaseConflictTips {
                target_branch: target_branch.clone(),
                original_branch_tip: original_branch_tip.clone(),
                base_branch_tip: base_branch_tip.clone(),
            }),
            ConflictKind::Merge { .. } | ConflictKind::CherryPick { .. } => None,
        }
    }

    pub(super) fn continue_rebase_operation(&mut self, cx: &mut Context<'_, Self>) {
        let Some(state) = self.operation.state.as_ref() else {
            return;
        };
        if self.operation.conflict.is_none() {
            self.end_operation_flow(cx);
            return;
        }
        if state.original_branch_tip.is_none() || self.rebase_conflict_tips().is_none() {
            log::error!("[Rebase] - Invalid state - Rebase ended during the conflicts step.");
            self.end_operation_flow(cx);
            return;
        }
        self.set_operation_step(OperationStep::ShowProgress, cx);
        let git = self.services.git.clone();
        let repository = self.repository.clone();
        let files = self.changes.working_directory().files().to_vec();
        let resolutions = self.conflict_resolutions();
        let (callback, receiver) = progress_channel();
        let delay = cx.background_executor().timer(PROGRESS_DISPLAY_DELAY);
        let work = cx.background_spawn(async move {
            delay.await;
            let result =
                continue_rebase(&git, &repository, &files, &resolutions, Some(callback)).await?;
            let tip = get_commit(&git, &repository, HEAD).await?;
            Ok((result, tip.map(|commit| commit.sha)))
        });
        Self::follow_operation_progress(receiver, cx);
        self.operation.task = Some(cx.spawn(async move |this, cx| {
            let outcome = work.await;
            this.update(cx, |this, cx| this.finish_continue_rebase(outcome, cx))
                .ok();
        }));
    }

    fn finish_continue_rebase(&mut self, outcome: RebaseOutcome, cx: &mut Context<'_, Self>) {
        log::info!("[continueRebase] completed rebase - got {outcome:?}");
        match outcome {
            Ok((RebaseResult::CompletedWithoutError, tip)) => self.complete_rebase(tip, cx),
            Ok((RebaseResult::ConflictsEncountered | RebaseResult::AlreadyUpToDate, _)) => {}
            Ok((
                RebaseResult::OutstandingFilesNotStaged
                | RebaseResult::Aborted
                | RebaseResult::Error,
                _,
            )) => Self::emit_operation(OperationEvent::CloseOperationPopup, cx),
            Err(error) => {
                Self::emit_operation(OperationEvent::CloseOperationPopup, cx);
                Self::report(error, cx);
            }
        }
        self.refresh(cx);
    }

    pub(super) fn abort_rebase_with(&mut self, cx: &mut Context<'_, Self>) {
        let git = self.services.git.clone();
        let repository = self.repository.clone();
        let work = cx.background_spawn(async move { abort_rebase(&git, &repository).await });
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

    pub(super) fn initialize_rebase_from_conflicts(&mut self, cx: &mut Context<'_, Self>) {
        let Some(tips) = self.rebase_conflict_tips() else {
            return;
        };
        let git = self.services.git.clone();
        let repository = self.repository.clone();
        let load = cx.background_spawn(async move { get_rebase_snapshot(&git, &repository).await });
        cx.spawn(async move |this, cx| {
            let snapshot = match load.await {
                Ok(Some(snapshot)) => snapshot,
                Ok(None) => return,
                Err(error) => {
                    log::error!("Could not read the rebase in progress: {error}");
                    return;
                }
            };
            this.update(cx, |this, cx| {
                if this.operation.state.is_some() || this.rebase_conflict_tips().is_none() {
                    return;
                }
                let detail = OperationDetail::Rebase {
                    source_branch: None,
                    commits: snapshot.commits,
                    current_tip: Some(tips.base_branch_tip),
                };
                let target = target_branch(&tips.target_branch, tips.original_branch_tip);
                this.initialize_operation(detail, target, cx);
                this.set_operation_progress(snapshot.progress, cx);
                Self::emit_operation(OperationEvent::ConflictsFound, cx);
            })
            .ok();
        })
        .detach();
    }

    pub(super) fn is_pull_stopped_by_rebase_conflicts(
        operation: Option<NetworkOperation>,
        error: &StateError,
    ) -> bool {
        let is_rebase_conflict = match error {
            StateError::Git(error) => error.is_kind(GitErrorKind::RebaseConflicts),
            StateError::Storage(_) | StateError::Model(_) | StateError::Message(_) => false,
        };
        operation == Some(NetworkOperation::Pull) && is_rebase_conflict
    }
}

fn target_branch(name: &str, tip: desktop_models::CommitSha) -> Option<Branch> {
    Some(Branch {
        name: BranchName::new(name).ok()?,
        upstream: None,
        tip,
        kind: BranchKind::Local,
        reference: format!("{LOCAL_BRANCH_PREFIX}{name}"),
    })
}
