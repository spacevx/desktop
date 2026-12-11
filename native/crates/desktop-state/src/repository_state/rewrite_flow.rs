use async_channel::Receiver;
use desktop_git::{
    GitResetMode, InteractiveRebaseResult, abort_interactive_rebase, continue_interactive_rebase,
    reset,
};
use desktop_models::MultiCommitOperationProgress;
use gpui_kit::{AppContext, Context};

use super::{RepositoryState, operation::OperationEvent};
use crate::{
    Banner, ConflictKind, ConflictsStep, OperationDetail, OperationStep, RewriteBanner,
    RewriteKind, StateError, UndoPoint,
};

fn rewrite_kind(detail: &OperationDetail) -> Option<RewriteKind> {
    match detail {
        OperationDetail::Squash { .. } => Some(RewriteKind::Squash),
        OperationDetail::Reorder { .. } => Some(RewriteKind::Reorder),
        OperationDetail::Rebase { .. }
        | OperationDetail::CherryPick { .. }
        | OperationDetail::Merge { .. } => None,
    }
}

fn involved_count(detail: &OperationDetail) -> usize {
    match detail {
        OperationDetail::Squash { plan, .. } => plan.to_squash.len(),
        OperationDetail::Reorder { plan, .. } => plan.to_move.len(),
        OperationDetail::Rebase { commits, .. } | OperationDetail::CherryPick { commits, .. } => {
            commits.len()
        }
        OperationDetail::Merge { .. } => 0,
    }
}

pub(super) struct RewriteRun {
    pub(super) kind: RewriteKind,
    pub(super) count: usize,
    pub(super) our_branch: Option<String>,
}

impl RepositoryState {
    pub(super) fn follow_rewrite_progress(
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

    pub(super) fn finish_rewrite(
        &mut self,
        run: &RewriteRun,
        result: Result<InteractiveRebaseResult, StateError>,
        cx: &mut Context<'_, Self>,
    ) {
        match result {
            Ok(InteractiveRebaseResult::CompletedWithoutError) => {
                self.complete_rewrite(run.kind, run.count, cx);
            }
            Ok(InteractiveRebaseResult::ConflictsEncountered) => {
                let step = ConflictsStep {
                    our_branch: run.our_branch.clone(),
                    their_branch: Some(run.kind.their_branch_label().to_owned()),
                };
                self.set_operation_step(OperationStep::ShowConflicts(step), cx);
                Self::show_operation_popup(cx);
            }
            Ok(
                InteractiveRebaseResult::AlreadyUpToDate
                | InteractiveRebaseResult::OutstandingFilesNotStaged
                | InteractiveRebaseResult::Aborted,
            ) => self.end_operation_flow(cx),
            Err(error) => {
                Self::report(error, cx);
                self.end_operation_flow(cx);
            }
        }
        self.refresh(cx);
    }

    fn complete_rewrite(&mut self, kind: RewriteKind, count: usize, cx: &mut Context<'_, Self>) {
        Self::emit_operation(OperationEvent::CloseOperationPopup, cx);
        let undo = self.operation.state.as_ref().and_then(|state| {
            Some(UndoPoint {
                kind,
                sha: state.original_branch_tip.clone()?,
                branch_name: state.target_branch.as_ref()?.name.as_str().to_owned(),
                count,
            })
        });
        if let Some(undo) = undo {
            let banner = Banner::CommitsRewritten(RewriteBanner::Successful(undo));
            Self::emit_operation(OperationEvent::ShowBanner(banner), cx);
        }
        self.end_operation(cx);
    }

    pub(super) fn continue_rewrite(&mut self, cx: &mut Context<'_, Self>) {
        let Some(state) = self.operation.state.as_ref() else {
            return;
        };
        let Some(kind) = rewrite_kind(&state.detail) else {
            return;
        };
        let count = involved_count(&state.detail).saturating_add(1);
        let Some(conflict) = &self.operation.conflict else {
            self.end_operation_flow(cx);
            return;
        };
        let ConflictKind::Rebase { target_branch, .. } = &conflict.kind else {
            log::error!("[{kind:?}] invalid state - the conflicts are not from a rebase");
            self.end_operation_flow(cx);
            return;
        };
        let run = RewriteRun {
            kind,
            count,
            our_branch: Some(target_branch.clone()),
        };
        let files = self.changes.working_directory().files().to_vec();
        let resolutions = self.conflict_resolutions();
        self.set_operation_step(OperationStep::ShowProgress, cx);
        let git = self.services.git.clone();
        let repository = self.repository.clone();
        let (sender, receiver) = async_channel::unbounded();
        let progress = Box::new(move |update| {
            sender.try_send(update).ok();
        });
        let work = cx.background_spawn(async move {
            continue_interactive_rebase(&git, &repository, &files, &resolutions, Some(progress))
                .await
                .map_err(StateError::from)
        });
        Self::follow_rewrite_progress(receiver, cx);
        self.operation.task = Some(cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |this, cx| this.finish_rewrite(&run, result, cx))
                .ok();
        }));
    }

    pub(super) fn abort_rewrite(&self, cx: &mut Context<'_, Self>) {
        let git = self.services.git.clone();
        let repository = self.repository.clone();
        let work =
            cx.background_spawn(async move { abort_interactive_rebase(&git, &repository).await });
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

    pub fn undo_rewrite(&mut self, undo: &UndoPoint, cx: &mut Context<'_, Self>) {
        if !self.changes.working_directory().files().is_empty() {
            log::error!(
                "[undoMultiCommitOperation] could not undo {:?}: it would delete the local changes",
                undo.kind
            );
            return;
        }
        let is_same_branch = self
            .valid_branch()
            .is_some_and(|branch| branch.name.as_str() == undo.branch_name);
        if !is_same_branch {
            log::error!(
                "[undoMultiCommitOperation] could not undo {:?}: no longer on {}",
                undo.kind,
                undo.branch_name
            );
            return;
        }
        let git = self.services.git.clone();
        let repository = self.repository.clone();
        let sha = undo.sha.to_string();
        let banner = RewriteBanner::Undone {
            kind: undo.kind,
            count: undo.count,
        };
        let work =
            cx.background_spawn(
                async move { reset(&git, &repository, GitResetMode::Hard, &sha).await },
            );
        cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |this, cx| {
                match result {
                    Ok(()) => {
                        let banner = Banner::CommitsRewritten(banner);
                        Self::emit_operation(OperationEvent::ShowBanner(banner), cx);
                    }
                    Err(error) => Self::report(error, cx),
                }
                this.refresh(cx);
            })
            .ok();
        })
        .detach();
    }
}
