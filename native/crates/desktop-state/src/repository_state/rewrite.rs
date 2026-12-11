use std::sync::Arc;

use desktop_git::{
    Git, GitError, InteractiveRebaseResult, ReorderRequest, SquashRequest,
    do_merge_commits_exist_after_commit, format_commit_message, get_branches, get_commits_in_range,
    reorder, rev_range, squash,
};
use desktop_models::{Branch, Commit, MultiCommitOperationProgress, ProgressStep, Repository};
use gpui_kit::{AppContext, Context};

use super::{RepositoryEvent, RepositoryState, rewrite_flow::RewriteRun};
use crate::{
    AppState, ForcePushCheck, OperationDetail, OperationPopup, OperationStep, Popup, ReorderPlan,
    RetryAction, RewriteKind, SquashMessageRequest, SquashPlan, StateError,
};

const SQUASH_MERGE_ERROR: &str = "Unable to squash. Squashing replays all commits up to the last one required for the squash. A merge commit cannot exist among those commits.";
const REORDER_MERGE_ERROR: &str = "Unable to reorder. Reordering replays all commits up to the last one required for the reorder. A merge commit cannot exist among those commits.";
const REMOTE_PREFIX: &str = "refs/remotes/";

fn initial_progress(commits: &[Arc<Commit>]) -> MultiCommitOperationProgress {
    MultiCommitOperationProgress {
        step: ProgressStep::default(),
        current_commit_summary: commits
            .first()
            .map_or_else(String::new, |commit| commit.summary.clone()),
        position: 1,
        total_commit_count: commits.len(),
    }
}

async fn warn_about_remote_commits(
    git: &Git,
    repository: &Repository,
    branch: &Branch,
    oldest_commit_ref: Option<&str>,
) -> Result<bool, GitError> {
    let Some(upstream) = &branch.upstream else {
        return Ok(false);
    };
    let prefix = format!("{REMOTE_PREFIX}{}", upstream.as_str());
    if get_branches(git, repository, &[prefix.as_str()])
        .await?
        .is_empty()
    {
        return Ok(false);
    }
    let Some(oldest) = oldest_commit_ref else {
        return Ok(true);
    };
    let range = rev_range(oldest, upstream.as_str());
    let remote_commits = get_commits_in_range(git, repository, &range).await?;
    Ok(remote_commits.is_some_and(|commits| !commits.is_empty()))
}

enum Rewrite {
    Squash(SquashPlan),
    Reorder(ReorderPlan),
}

impl Rewrite {
    const fn last_retained_commit_ref(&self) -> Option<&String> {
        match self {
            Self::Squash(plan) => plan.last_retained_commit_ref.as_ref(),
            Self::Reorder(plan) => plan.last_retained_commit_ref.as_ref(),
        }
    }

    fn commits(&self) -> &[Arc<Commit>] {
        match self {
            Self::Squash(plan) => &plan.to_squash,
            Self::Reorder(plan) => &plan.to_move,
        }
    }

    const fn kind(&self) -> RewriteKind {
        match self {
            Self::Squash(_) => RewriteKind::Squash,
            Self::Reorder(_) => RewriteKind::Reorder,
        }
    }
}

impl RepositoryState {
    pub fn request_squash(&mut self, request: SquashMessageRequest, cx: &mut Context<'_, Self>) {
        let reference = request.last_retained_commit_ref.clone();
        self.check_merge_commits(reference, SQUASH_MERGE_ERROR, cx, move |_, cx| {
            let popup =
                Popup::Operation(Box::new(OperationPopup::SquashMessage(Box::new(request))));
            cx.emit(RepositoryEvent::ShowPopup(Box::new(popup)));
        });
    }

    pub fn request_reorder(&mut self, plan: ReorderPlan, cx: &mut Context<'_, Self>) {
        let reference = plan.last_retained_commit_ref.clone();
        self.check_merge_commits(reference, REORDER_MERGE_ERROR, cx, move |this, cx| {
            this.reorder(plan, ForcePushCheck::Ask, cx);
        });
    }

    fn check_merge_commits(
        &self,
        reference: Option<String>,
        message: &'static str,
        cx: &mut Context<'_, Self>,
        proceed: impl FnOnce(&mut Self, &mut Context<'_, Self>) + 'static,
    ) {
        let git = self.services.git.clone();
        let repository = self.repository.clone();
        let check = cx.background_spawn(async move {
            do_merge_commits_exist_after_commit(&git, &repository, reference.as_deref()).await
        });
        cx.spawn(async move |this, cx| {
            let result = check.await;
            this.update(cx, |this, cx| match result {
                Ok(false) => proceed(this, cx),
                Ok(true) => Self::report(StateError::Message(message.to_owned()), cx),
                Err(error) => Self::report(error, cx),
            })
            .ok();
        })
        .detach();
    }

    pub fn squash(&mut self, plan: SquashPlan, check: ForcePushCheck, cx: &mut Context<'_, Self>) {
        self.start_rewrite(Rewrite::Squash(plan), check, cx);
    }

    pub fn reorder(
        &mut self,
        plan: ReorderPlan,
        check: ForcePushCheck,
        cx: &mut Context<'_, Self>,
    ) {
        self.start_rewrite(Rewrite::Reorder(plan), check, cx);
    }

    pub fn begin_rewrite_after_warning(&mut self, cx: &mut Context<'_, Self>) {
        let detail = self
            .operation
            .state
            .as_ref()
            .map(|state| state.detail.clone());
        match detail {
            Some(OperationDetail::Squash { plan, .. }) => {
                self.squash(*plan, ForcePushCheck::Skip, cx);
            }
            Some(OperationDetail::Reorder { plan, .. }) => {
                self.reorder(*plan, ForcePushCheck::Skip, cx);
            }
            Some(
                OperationDetail::Rebase { .. }
                | OperationDetail::CherryPick { .. }
                | OperationDetail::Merge { .. },
            )
            | None => self.end_operation_flow(cx),
        }
    }

    fn has_blocking_changes(&self, rewrite: &Rewrite, cx: &mut Context<'_, Self>) -> bool {
        let files = self.changes.working_directory().files();
        if files.is_empty() {
            return false;
        }
        let retry = match rewrite {
            Rewrite::Squash(plan) => RetryAction::Squash(Box::new(plan.clone())),
            Rewrite::Reorder(plan) => RetryAction::Reorder(Box::new(plan.clone())),
        };
        let files = files.iter().map(|file| file.path.clone()).collect();
        let popup = OperationPopup::LocalChangesOverwritten { retry, files };
        cx.emit(RepositoryEvent::ShowPopup(Box::new(Popup::Operation(
            Box::new(popup),
        ))));
        true
    }

    fn start_rewrite(
        &mut self,
        rewrite: Rewrite,
        check: ForcePushCheck,
        cx: &mut Context<'_, Self>,
    ) {
        if self.has_blocking_changes(&rewrite, cx) {
            return;
        }
        let Some(branch) = self.valid_branch().cloned() else {
            log::info!(
                "[{:?}] invalid tip state - could not rewrite history",
                rewrite.kind()
            );
            return;
        };
        let current_tip = Some(branch.tip.clone());
        let detail = match &rewrite {
            Rewrite::Squash(plan) => OperationDetail::Squash {
                plan: Box::new(plan.clone()),
                current_tip,
            },
            Rewrite::Reorder(plan) => OperationDetail::Reorder {
                plan: Box::new(plan.clone()),
                current_tip,
            },
        };
        self.initialize_operation(detail, Some(branch.clone()), cx);
        self.operation.progress = Some(initial_progress(rewrite.commits()));
        match check {
            ForcePushCheck::Skip => self.run_rewrite(rewrite, cx),
            ForcePushCheck::Ask => {
                Self::show_operation_popup(cx);
                self.warn_or_run(rewrite, branch, cx);
            }
        }
    }

    fn warn_or_run(&mut self, rewrite: Rewrite, branch: Branch, cx: &mut Context<'_, Self>) {
        let git = self.services.git.clone();
        let repository = self.repository.clone();
        let oldest = rewrite.last_retained_commit_ref().cloned();
        let target = branch;
        let lookup = cx.background_spawn(async move {
            warn_about_remote_commits(&git, &repository, &target, oldest.as_deref()).await
        });
        self.operation.task = Some(cx.spawn(async move |this, cx| {
            let is_asking = cx.update(|cx| {
                AppState::global(cx)
                    .read(cx)
                    .confirmations()
                    .commit_operations
                    .force_push
            });
            let is_warning = is_asking && lookup.await.unwrap_or(false);
            this.update(cx, |this, cx| {
                if !is_warning {
                    this.run_rewrite(rewrite, cx);
                    return;
                }
                this.set_operation_step(OperationStep::WarnForcePush, cx);
            })
            .ok();
        }));
    }

    fn run_rewrite(&mut self, rewrite: Rewrite, cx: &mut Context<'_, Self>) {
        let git = self.services.git.clone();
        let repository = self.repository.clone();
        let kind = rewrite.kind();
        if let Some(branch) = self.valid_branch() {
            log::info!(
                "[{kind:?}] starting rebase for {} at {}; to restore it: git checkout {} and git reset {} --hard",
                branch.name.as_str(),
                branch.tip,
                branch.name.as_str(),
                branch.tip
            );
        }
        let (sender, receiver) = async_channel::unbounded();
        let progress = Box::new(move |update| {
            sender.try_send(update).ok();
        });
        let count = match &rewrite {
            Rewrite::Squash(plan) => plan.to_squash.len().saturating_add(1),
            Rewrite::Reorder(plan) => plan.to_move.len(),
        };
        let work = cx.background_spawn(async move {
            match rewrite {
                Rewrite::Squash(plan) => run_squash(&git, &repository, plan, progress).await,
                Rewrite::Reorder(plan) => run_reorder(&git, &repository, plan, progress).await,
            }
        });
        Self::follow_rewrite_progress(receiver, cx);
        let run = RewriteRun {
            kind,
            count,
            our_branch: self
                .valid_branch()
                .map(|branch| branch.name.as_str().to_owned()),
        };
        self.operation.task = Some(cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |this, cx| this.finish_rewrite(&run, result, cx))
                .ok();
        }));
    }
}

async fn run_squash(
    git: &Git,
    repository: &Repository,
    plan: SquashPlan,
    progress: desktop_git::RebaseProgressCallback,
) -> Result<InteractiveRebaseResult, StateError> {
    let message = format_commit_message(git, repository, &plan.commit_context).await?;
    let to_squash: Vec<Commit> = plan
        .to_squash
        .iter()
        .map(|commit| Commit::clone(commit))
        .collect();
    let request = SquashRequest {
        to_squash: &to_squash,
        squash_onto: &plan.squash_onto,
        last_retained_commit_ref: plan.last_retained_commit_ref.as_deref(),
        commit_message: message,
    };
    Ok(squash(git, repository, request, Some(progress)).await?)
}

async fn run_reorder(
    git: &Git,
    repository: &Repository,
    plan: ReorderPlan,
    progress: desktop_git::RebaseProgressCallback,
) -> Result<InteractiveRebaseResult, StateError> {
    let to_move: Vec<Commit> = plan
        .to_move
        .iter()
        .map(|commit| Commit::clone(commit))
        .collect();
    let request = ReorderRequest {
        to_move: &to_move,
        before_commit: plan.before_commit.as_deref(),
        last_retained_commit_ref: plan.last_retained_commit_ref.as_deref(),
    };
    Ok(reorder(git, repository, request, Some(progress)).await?)
}
