use async_channel::Receiver;
use desktop_git::{
    GitError, GitErrorKind, RebaseProgressCallback, RebaseResult, get_commit, rebase,
};
use desktop_models::{Branch, CommitOneLine, CommitSha, MultiCommitOperationProgress};
use gpui_kit::{AppContext, Context};

use super::{RepositoryEvent, RepositoryState, operation::OperationEvent};
use crate::{
    Banner, ChooseBranchStep, OperationDetail, OperationPopup, OperationStep, Popup, RetryAction,
    initial_operation_progress, parse_files_to_be_overwritten, warn_about_remote_commits,
};

const LOCAL_CHANGES_ERRORS: [GitErrorKind; 3] = [
    GitErrorKind::LocalChangesOverwritten,
    GitErrorKind::MergeWithLocalChanges,
    GitErrorKind::RebaseWithLocalChanges,
];
const HEAD: &str = "HEAD";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ForcePushWarning {
    WhenRewritingRemoteCommits,
    Skipped,
}

#[derive(Clone, Debug)]
pub(super) struct RebaseRequest {
    pub(super) base: Branch,
    pub(super) target: Branch,
}

pub(super) type RebaseOutcome = Result<(RebaseResult, Option<CommitSha>), GitError>;

pub(super) fn progress_channel() -> (
    RebaseProgressCallback,
    Receiver<MultiCommitOperationProgress>,
) {
    let (sender, receiver) = async_channel::unbounded();
    let callback: RebaseProgressCallback = Box::new(move |progress| {
        sender.try_send(progress).ok();
    });
    (callback, receiver)
}

impl RepositoryState {
    pub fn start_rebase_operation(
        &mut self,
        initial_branch: Option<Branch>,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(current_branch) = self.valid_branch().cloned() else {
            log::error!("Tip is not in a valid state, which is required to start the rebase flow");
            return;
        };
        let detail = OperationDetail::Rebase {
            source_branch: None,
            commits: Vec::new(),
            current_tip: Some(current_branch.tip.clone()),
        };
        self.initialize_operation(detail, Some(current_branch.clone()), cx);
        let step = ChooseBranchStep {
            default_branch: self.default_branch.clone(),
            current_branch,
            all_branches: self.branches.clone(),
            recent_branches: self.recent_branches.clone(),
            initial_branch,
        };
        self.set_operation_step(OperationStep::ChooseBranch(Box::new(step)), cx);
        Self::show_operation_popup(cx);
    }

    pub fn start_rebase(
        &mut self,
        base: Branch,
        commits: Vec<CommitOneLine>,
        warning: ForcePushWarning,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(target) = self.valid_branch().cloned() else {
            log::error!("Tip is not in a valid state, which is required to start a rebase");
            return;
        };
        let progress = initial_operation_progress(&commits);
        let detail = OperationDetail::Rebase {
            source_branch: Some(base.clone()),
            commits,
            current_tip: Some(base.tip.clone()),
        };
        self.initialize_operation(detail, Some(target.clone()), cx);
        self.set_operation_progress(progress, cx);
        let request = RebaseRequest { base, target };
        match warning {
            ForcePushWarning::Skipped => self.run_rebase(request, cx),
            ForcePushWarning::WhenRewritingRemoteCommits => {
                self.warn_or_run_rebase(request, cx);
            }
        }
    }

    fn warn_or_run_rebase(&mut self, request: RebaseRequest, cx: &mut Context<'_, Self>) {
        let git = self.services.git.clone();
        let repository = self.repository.clone();
        let base = request.base.clone();
        let oldest = request.target.tip.clone();
        let check = cx.background_spawn(async move {
            warn_about_remote_commits(&git, &repository, &base, Some(oldest.as_str())).await
        });
        cx.spawn(async move |this, cx| {
            let should_warn = check.await.unwrap_or_else(|error| {
                log::error!("Could not check the remote commits before rebasing: {error}");
                false
            });
            this.update(cx, |this, cx| {
                if should_warn {
                    this.set_operation_step(OperationStep::WarnForcePush, cx);
                } else {
                    this.run_rebase(request, cx);
                }
            })
            .ok();
        })
        .detach();
    }

    pub fn begin_operation_after_force_push_warning(&mut self, cx: &mut Context<'_, Self>) {
        let Some(state) = self.operation.state.as_ref() else {
            return;
        };
        match &state.detail {
            OperationDetail::Rebase {
                source_branch: Some(base),
                commits,
                ..
            } => {
                let (base, commits) = (base.clone(), commits.clone());
                self.start_rebase(base, commits, ForcePushWarning::Skipped, cx);
            }
            OperationDetail::Squash { .. } | OperationDetail::Reorder { .. } => {
                self.begin_rewrite_after_warning(cx);
            }
            detail @ (OperationDetail::Rebase { .. }
            | OperationDetail::CherryPick { .. }
            | OperationDetail::Merge { .. }) => {
                log::error!(
                    "[{}] - Invalid state - the operation ended while warning about force push",
                    detail.kind().label()
                );
                self.end_operation_flow(cx);
            }
        }
    }

    pub(super) fn run_rebase(&mut self, request: RebaseRequest, cx: &mut Context<'_, Self>) {
        let RebaseRequest { base, target } = &request;
        let before = target.tip.as_str();
        log::info!("[rebase] starting rebase for {} at {before}", target.name);
        log::info!(
            "[rebase] to restore the previous state if this completed rebase is unsatisfactory:"
        );
        log::info!("[rebase] - git checkout {}", target.name);
        log::info!("[rebase] - git reset {before} --hard");
        let git = self.services.git.clone();
        let repository = self.repository.clone();
        let (base, target) = (base.clone(), target.clone());
        let (callback, receiver) = progress_channel();
        let work = cx.background_spawn(async move {
            let result = rebase(&git, &repository, &base, &target, Some(callback)).await?;
            let tip = get_commit(&git, &repository, HEAD).await?;
            Ok((result, tip.map(|commit| commit.sha)))
        });
        Self::follow_operation_progress(receiver, cx);
        self.operation.task = Some(cx.spawn(async move |this, cx| {
            let outcome = work.await;
            this.update(cx, |this, cx| this.finish_rebase(outcome, request, cx))
                .ok();
        }));
    }

    fn finish_rebase(
        &mut self,
        outcome: RebaseOutcome,
        request: RebaseRequest,
        cx: &mut Context<'_, Self>,
    ) {
        log::info!("[rebase] completed rebase - got {outcome:?}");
        match outcome {
            Ok((RebaseResult::ConflictsEncountered, _)) => {}
            Ok((RebaseResult::AlreadyUpToDate, _)) => {
                let banner = Banner::BranchAlreadyUpToDate {
                    our_branch: request.target.name.as_str().to_owned(),
                    their_branch: Some(request.base.name.as_str().to_owned()),
                };
                Self::emit_operation(OperationEvent::ShowBanner(banner), cx);
                self.end_operation_flow(cx);
            }
            Ok((RebaseResult::CompletedWithoutError, tip)) => {
                self.complete_rebase(tip, cx);
            }
            Ok((
                RebaseResult::Error
                | RebaseResult::Aborted
                | RebaseResult::OutstandingFilesNotStaged,
                _,
            )) => self.end_operation_flow(cx),
            Err(error) => {
                self.end_operation_flow(cx);
                Self::report_rebase_error(error, request, cx);
            }
        }
        self.refresh(cx);
    }

    pub(super) fn complete_rebase(&mut self, tip: Option<CommitSha>, cx: &mut Context<'_, Self>) {
        let Some(state) = self.operation.state.as_ref() else {
            log::error!("[completeMultiCommitOperation] - No multi commit operation to complete.");
            return;
        };
        let target = state.target_branch.clone();
        let banner = Banner::SuccessfulRebase {
            target_branch: target
                .as_ref()
                .map_or_else(String::new, |branch| branch.name.as_str().to_owned()),
            base_branch: state
                .detail
                .source_branch()
                .map(|branch| branch.name.as_str().to_owned()),
        };
        let original_tip = state.original_branch_tip.clone();
        Self::emit_operation(OperationEvent::ShowBanner(banner), cx);
        if let (Some(target), Some(tip), Some(original_tip)) = (target, tip, original_tip) {
            self.add_branch_to_force_push_list(target.name.as_str(), tip, &original_tip, cx);
        }
        self.end_operation_flow(cx);
    }

    fn report_rebase_error(error: GitError, request: RebaseRequest, cx: &mut Context<'_, Self>) {
        let is_local_changes = error
            .kind()
            .is_some_and(|kind| LOCAL_CHANGES_ERRORS.contains(&kind));
        let Some(failure) = error.failure().filter(|_| is_local_changes) else {
            Self::report(error, cx);
            return;
        };
        let files = parse_files_to_be_overwritten(&failure.output.stderr_text());
        let retry = RetryAction::Rebase {
            base_branch: Box::new(request.base),
            target_branch: Box::new(request.target),
        };
        let popup = OperationPopup::LocalChangesOverwritten { retry, files };
        cx.emit(RepositoryEvent::ShowPopup(Box::new(Popup::Operation(
            Box::new(popup),
        ))));
    }

    pub(super) fn retry_rebase(
        &mut self,
        base: Branch,
        target: Branch,
        cx: &mut Context<'_, Self>,
    ) {
        if self.operation.state.is_none() {
            let detail = OperationDetail::Rebase {
                source_branch: Some(base.clone()),
                commits: Vec::new(),
                current_tip: Some(base.tip.clone()),
            };
            self.initialize_operation(detail, Some(target.clone()), cx);
            self.set_operation_progress(initial_operation_progress(&[]), cx);
            Self::show_operation_popup(cx);
        }
        self.run_rebase(RebaseRequest { base, target }, cx);
    }
}
