use desktop_git::{
    Git, GitError, GitErrorKind, GitResetMode, MergeMethod, MergeResult, abort_merge,
    create_merge_commit, merge, reset,
};
use desktop_models::{Branch, Repository, WorkingDirectoryFileChange};
use gpui_kit::{AppContext, Context};

use super::{
    CommitMessage, RepositoryEvent, RepositorySection, RepositoryState, operation::OperationEvent,
};
use crate::{
    Banner, ChooseBranchStep, ConflictKind, ForcePushCheck, ManualResolutions, OperationDetail,
    OperationPopup, OperationStep, Popup, RetryAction, parse_files_to_be_overwritten,
};

const LOCAL_CHANGES_ERRORS: [GitErrorKind; 3] = [
    GitErrorKind::LocalChangesOverwritten,
    GitErrorKind::MergeWithLocalChanges,
    GitErrorKind::RebaseWithLocalChanges,
];

fn conflicted(files: &[WorkingDirectoryFileChange]) -> Vec<WorkingDirectoryFileChange> {
    files
        .iter()
        .filter(|file| file.status.conflict().is_some())
        .cloned()
        .collect()
}

async fn abort_squash_merge(
    git: &Git,
    repository: &Repository,
    files: &[WorkingDirectoryFileChange],
    previous_tip: Option<String>,
) -> Result<(), GitError> {
    create_merge_commit(git, repository, files, &ManualResolutions::new()).await?;
    let Some(previous_tip) = previous_tip else {
        log::error!("Could not abort the squash merge: the tip was invalid");
        return Ok(());
    };
    reset(git, repository, GitResetMode::Hard, &previous_tip).await
}

struct MergeRequest {
    branch: Branch,
    method: MergeMethod,
    our_branch: Option<String>,
}

impl RepositoryState {
    pub fn start_merge_operation(
        &mut self,
        method: MergeMethod,
        initial_branch: Option<Branch>,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(current_branch) = self.valid_branch().cloned() else {
            log::error!("The tip is not valid, which is required to start a merge");
            return;
        };
        let detail = OperationDetail::Merge {
            method,
            source_branch: None,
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

    pub fn merge_branch(
        &mut self,
        branch: Branch,
        method: MergeMethod,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(state) = &mut self.operation.state else {
            log::error!("Not in a merge operation");
            return;
        };
        let OperationDetail::Merge { source_branch, .. } = &mut state.detail else {
            log::error!("Not in a merge operation");
            return;
        };
        *source_branch = Some(branch.clone());
        let our_branch = self.valid_branch().map(|tip| tip.name.as_str().to_owned());
        let git = self.services.git.clone();
        let repository = self.repository.clone();
        let name = branch.name.as_str().to_owned();
        let work =
            cx.background_spawn(async move { merge(&git, &repository, &name, method).await });
        let request = MergeRequest {
            branch,
            method,
            our_branch,
        };
        self.operation.task = Some(cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |this, cx| this.finish_merge(result, request, cx))
                .ok();
        }));
    }

    fn finish_merge(
        &mut self,
        result: Result<MergeResult, GitError>,
        request: MergeRequest,
        cx: &mut Context<'_, Self>,
    ) {
        let MergeRequest {
            branch,
            method,
            our_branch,
        } = request;
        let their_branch = Some(branch.name.as_str().to_owned());
        let banner = match (result, our_branch) {
            (Ok(MergeResult::Success), Some(our_branch)) => Some(Banner::SuccessfulMerge {
                our_branch,
                their_branch,
            }),
            (Ok(MergeResult::AlreadyUpToDate), Some(our_branch)) => {
                Some(Banner::BranchAlreadyUpToDate {
                    our_branch,
                    their_branch,
                })
            }
            (Ok(MergeResult::Success | MergeResult::AlreadyUpToDate | MergeResult::Failed), _) => {
                None
            }
            (Err(error), _) => {
                Self::report_merge_error(error, &branch, method, cx);
                None
            }
        };
        if let Some(banner) = banner {
            Self::emit_operation(OperationEvent::ShowBanner(banner), cx);
            self.end_operation(cx);
        }
        self.refresh(cx);
    }

    fn report_merge_error(
        error: GitError,
        branch: &Branch,
        method: MergeMethod,
        cx: &mut Context<'_, Self>,
    ) {
        let is_local_changes = error
            .kind()
            .is_some_and(|kind| LOCAL_CHANGES_ERRORS.contains(&kind));
        let Some(failure) = error.failure().filter(|_| is_local_changes) else {
            Self::report(error, cx);
            return;
        };
        let files = parse_files_to_be_overwritten(&failure.output.stderr_text());
        let retry = RetryAction::Merge {
            their_branch: Box::new(branch.clone()),
            method,
        };
        let popup = OperationPopup::LocalChangesOverwritten { retry, files };
        cx.emit(RepositoryEvent::ShowPopup(Box::new(Popup::Operation(
            Box::new(popup),
        ))));
    }

    pub fn retry(&mut self, action: RetryAction, cx: &mut Context<'_, Self>) {
        match action {
            RetryAction::Merge {
                their_branch,
                method,
            } => {
                if self.operation.state.is_none() {
                    let detail = OperationDetail::Merge {
                        method,
                        source_branch: None,
                    };
                    let current = self.valid_branch().cloned();
                    self.initialize_operation(detail, current, cx);
                }
                self.merge_branch(*their_branch, method, cx);
            }
            RetryAction::CherryPick(retry) => self.retry_cherry_pick(*retry, cx),
            RetryAction::Rebase {
                base_branch,
                target_branch,
            } => self.retry_rebase(*base_branch, *target_branch, cx),
            RetryAction::Squash(plan) => self.squash(*plan, ForcePushCheck::Ask, cx),
            RetryAction::Reorder(plan) => self.reorder(*plan, ForcePushCheck::Ask, cx),
        }
    }

    pub(super) fn finish_conflicted_merge(
        &mut self,
        method: MergeMethod,
        their_branch: Option<String>,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(conflict) = &self.operation.conflict else {
            log::error!("Conflict state missing, no merge will be committed");
            self.end_operation_flow(cx);
            return;
        };
        let our_branch = match &conflict.kind {
            ConflictKind::Merge { current_branch, .. } => current_branch.clone(),
            ConflictKind::Rebase { .. } | ConflictKind::CherryPick { .. } => {
                self.end_operation_flow(cx);
                return;
            }
        };
        let files = conflicted(self.changes.working_directory().files());
        let resolutions = self.conflict_resolutions();
        let git = self.services.git.clone();
        let repository = self.repository.clone();
        let work = cx.background_spawn(async move {
            create_merge_commit(&git, &repository, &files, &resolutions).await
        });
        log::info!("Finishing a {method:?} merge after resolving its conflicts");
        self.operation.task = Some(cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |this, cx| {
                match result {
                    Ok(_) => {
                        let banner = Banner::SuccessfulMerge {
                            our_branch,
                            their_branch,
                        };
                        Self::emit_operation(OperationEvent::ShowBanner(banner), cx);
                        this.commit_message = CommitMessage::default();
                        this.select_section(RepositorySection::Changes, cx);
                        this.end_operation_flow(cx);
                    }
                    Err(error) => Self::report(error, cx),
                }
                this.refresh(cx);
            })
            .ok();
        }));
    }

    pub(super) fn abort_merge_with(&mut self, method: MergeMethod, cx: &mut Context<'_, Self>) {
        let git = self.services.git.clone();
        let repository = self.repository.clone();
        let files = conflicted(self.changes.working_directory().files());
        let previous_tip = self
            .valid_branch()
            .map(|branch| branch.tip.as_str().to_owned());
        let work = cx.background_spawn(async move {
            match method {
                MergeMethod::MergeCommit => abort_merge(&git, &repository).await,
                MergeMethod::Squash => {
                    abort_squash_merge(&git, &repository, &files, previous_tip).await
                }
            }
        });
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
