use desktop_git::{Git, MergeMethod};
use desktop_kit::tokens::rebase as metrics;
use desktop_models::{Branch, Repository};
use desktop_state::{
    AppState, Confirmation, ForcePushWarning, MessagePart, OperationDetail, RebasePreview,
    RepositoryState, can_start_merge, can_start_rebase, choose_branch_title, load_merge_preview,
    load_rebase_preview, rebase_button_tooltip, rebase_dialog_title,
};
use gpui_kit::{App, Context, Entity, Task};

use super::{merge_button::MergeOption, preview::BranchPreview};

pub(super) fn option_of(repository: &Entity<RepositoryState>, cx: &App) -> MergeOption {
    let detail = repository
        .read(cx)
        .multi_commit_operation()
        .map(|state| &state.detail);
    match detail {
        Some(OperationDetail::Rebase { .. }) => MergeOption::Rebase,
        Some(OperationDetail::Merge { method, .. }) => MergeOption::Merge(*method),
        Some(
            OperationDetail::CherryPick { .. }
            | OperationDetail::Squash { .. }
            | OperationDetail::Reorder { .. },
        )
        | None => MergeOption::Merge(MergeMethod::MergeCommit),
    }
}

pub(super) fn title(option: MergeOption, current: &str) -> Vec<MessagePart> {
    match option {
        MergeOption::Merge(method) => choose_branch_title(method, current),
        MergeOption::Rebase => rebase_dialog_title(current),
    }
}

pub(super) fn can_start(
    selected: Option<&Branch>,
    current: &Branch,
    preview: Option<&BranchPreview>,
) -> bool {
    match preview {
        Some(BranchPreview::Merge(preview)) => can_start_merge(selected, current, Some(*preview)),
        Some(BranchPreview::Rebase(preview)) => can_start_rebase(selected, current, Some(preview)),
        None => false,
    }
}

pub(super) fn tooltip(
    option: MergeOption,
    selected: Option<&Branch>,
    current: &Branch,
    preview: Option<&BranchPreview>,
) -> Option<&'static str> {
    let rebase = match preview {
        Some(BranchPreview::Rebase(preview)) => Some(preview),
        Some(BranchPreview::Merge(_)) | None => None,
    };
    match option {
        MergeOption::Rebase => rebase_button_tooltip(selected, current, rebase),
        MergeOption::Merge(_) => None,
    }
}

pub(super) fn load_preview<T: 'static>(
    option: MergeOption,
    repository: Repository,
    current: Branch,
    branch: Branch,
    cx: &mut Context<'_, T>,
) -> Task<BranchPreview> {
    let git: Git = desktop_state::Services::get(cx).git;
    match option {
        MergeOption::Merge(_) => cx.background_executor().spawn(async move {
            BranchPreview::Merge(load_merge_preview(&git, &repository, &current, &branch).await)
        }),
        MergeOption::Rebase => {
            let minimum = cx
                .background_executor()
                .timer(metrics::PREVIEW_MINIMUM_DURATION);
            cx.background_executor().spawn(async move {
                let preview = load_rebase_preview(&git, &repository, &branch, &current).await;
                minimum.await;
                BranchPreview::Rebase(preview)
            })
        }
    }
}

pub(super) const fn loading(option: MergeOption) -> BranchPreview {
    match option {
        MergeOption::Merge(_) => BranchPreview::Merge(desktop_state::MergePreview::Loading),
        MergeOption::Rebase => BranchPreview::Rebase(RebasePreview::Loading),
    }
}

pub(super) fn start(
    option: MergeOption,
    repository: &Entity<RepositoryState>,
    branch: Branch,
    preview: Option<&BranchPreview>,
    cx: &mut App,
) {
    match (option, preview) {
        (MergeOption::Merge(method), _) => repository.update(cx, |repository, cx| {
            repository.merge_branch(branch, method, cx);
        }),
        (
            MergeOption::Rebase,
            Some(BranchPreview::Rebase(RebasePreview::Clean { commits_ahead, .. })),
        ) => {
            let warning = if AppState::global(cx)
                .read(cx)
                .confirmations()
                .is_asking(Confirmation::ForcePush)
            {
                ForcePushWarning::WhenRewritingRemoteCommits
            } else {
                ForcePushWarning::Skipped
            };
            let commits = commits_ahead.clone();
            repository.update(cx, |repository, cx| {
                repository.start_rebase(branch, commits, warning, cx);
            });
        }
        (MergeOption::Rebase, _) => {}
    }
}

pub(super) fn change(
    option: MergeOption,
    repository: &Entity<RepositoryState>,
    selected: Option<Branch>,
    cx: &mut App,
) {
    repository.update(cx, |repository, cx| match option {
        MergeOption::Merge(method) => repository.start_merge_operation(method, selected, cx),
        MergeOption::Rebase => repository.start_rebase_operation(selected, cx),
    });
}
