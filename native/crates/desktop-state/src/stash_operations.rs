use desktop_git::{
    ChangedFile, Git, GitError, GitErrorKind, StashEntry, WhitespaceChanges,
    create_desktop_stash_entry, drop_desktop_stash_entry, get_commit_diff,
    get_last_desktop_stash_entry_for_branch, pop_stash_entry,
};
use desktop_models::{
    AppFileStatusKind, Branch, CommittedFileChange, Diff, Remote, Repository,
    WorkingDirectoryFileChange,
};

use crate::{ProgressSender, StateError, Tip, switch_branch};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UncommittedChangesStrategy {
    #[default]
    AskForConfirmation,
    StashOnCurrentBranch,
    MoveToNewBranch,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckoutDecision {
    AlreadyCheckedOut,
    ConfirmOverwriteStash,
    AskWhatToDoWithChanges,
    Checkout(UncommittedChangesStrategy),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CheckoutContext<'a> {
    pub tip: &'a Tip,
    pub has_changes: bool,
    pub has_stash: bool,
    pub explicit: Option<UncommittedChangesStrategy>,
    pub default: UncommittedChangesStrategy,
}

pub fn checkout_decision(target: &Branch, context: CheckoutContext<'_>) -> CheckoutDecision {
    let current = match context.tip {
        Tip::Valid(branch) => Some(branch),
        Tip::Unknown | Tip::Unborn { .. } | Tip::Detached { .. } => None,
    };
    if current.is_some_and(|branch| branch.name == target.name) {
        return CheckoutDecision::AlreadyCheckedOut;
    }
    let mut strategy = context.explicit.unwrap_or(context.default);
    if context.explicit.is_none()
        && strategy == UncommittedChangesStrategy::StashOnCurrentBranch
        && context.has_changes
        && context.has_stash
    {
        return CheckoutDecision::ConfirmOverwriteStash;
    }
    if current.is_none() {
        strategy = UncommittedChangesStrategy::MoveToNewBranch;
    }
    if strategy == UncommittedChangesStrategy::AskForConfirmation && context.has_changes {
        return CheckoutDecision::AskWhatToDoWithChanges;
    }
    CheckoutDecision::Checkout(strategy)
}

pub fn can_stash_all_changes(tip: &Tip, files: &[WorkingDirectoryFileChange]) -> bool {
    let is_on_branch = match tip {
        Tip::Valid(_) => true,
        Tip::Unknown | Tip::Unborn { .. } | Tip::Detached { .. } => false,
    };
    is_on_branch
        && !files.is_empty()
        && files
            .iter()
            .all(|file| file.kind() != AppFileStatusKind::Conflicted)
}

pub fn untracked_files(files: &[WorkingDirectoryFileChange]) -> Vec<WorkingDirectoryFileChange> {
    files
        .iter()
        .filter(|file| file.kind() == AppFileStatusKind::Untracked)
        .cloned()
        .collect()
}

pub async fn load_branch_stash(
    git: &Git,
    repository: &Repository,
    tip: &Tip,
) -> Result<Option<StashEntry>, GitError> {
    match tip {
        Tip::Valid(branch) => {
            get_last_desktop_stash_entry_for_branch(git, repository, branch.name.as_str()).await
        }
        Tip::Unknown | Tip::Unborn { .. } | Tip::Detached { .. } => Ok(None),
    }
}

pub async fn load_stashed_file_diff(
    git: &Git,
    repository: &Repository,
    file: &CommittedFileChange,
) -> Result<Diff, GitError> {
    get_commit_diff(
        git,
        repository,
        ChangedFile::Committed(file),
        &file.commitish,
        WhitespaceChanges::Shown,
    )
    .await
}

pub async fn stash_and_drop_previous_entry(
    git: &Git,
    repository: &Repository,
    branch_name: &str,
    untracked: &[WorkingDirectoryFileChange],
) -> Result<bool, GitError> {
    let previous = get_last_desktop_stash_entry_for_branch(git, repository, branch_name).await?;
    let is_created = create_desktop_stash_entry(git, repository, branch_name, untracked).await?;
    if let (true, Some(previous)) = (is_created, previous) {
        drop_desktop_stash_entry(git, repository, &previous.stash_sha).await?;
        log::info!(
            "Dropped stash '{}' associated with {}",
            previous.stash_sha,
            previous.branch_name
        );
    }
    Ok(is_created)
}

pub struct StrategicCheckout {
    pub branch: Branch,
    pub strategy: UncommittedChangesStrategy,
    pub tip: Tip,
    pub has_changes: bool,
    pub untracked: Vec<WorkingDirectoryFileChange>,
    pub remote: Option<Remote>,
}

async fn checkout_bringing_changes(
    git: &Git,
    repository: &Repository,
    checkout: &StrategicCheckout,
    sender: ProgressSender,
) -> Result<(), StateError> {
    let remote = checkout.remote.as_ref();
    let first_attempt =
        switch_branch(git, repository, &checkout.branch, remote, sender.clone()).await;
    let error = match first_attempt {
        Ok(()) => return Ok(()),
        Err(error) if error.is_kind(GitErrorKind::LocalChangesOverwritten) => error,
        Err(error) => return Err(error.into()),
    };
    let target = checkout.branch.name.as_str();
    let is_created =
        create_desktop_stash_entry(git, repository, target, &checkout.untracked).await?;
    let stash = if is_created {
        get_last_desktop_stash_entry_for_branch(git, repository, target).await?
    } else {
        None
    };
    let Some(stash) = stash else {
        return Err(error.into());
    };
    switch_branch(git, repository, &checkout.branch, remote, sender).await?;
    pop_stash_entry(git, repository, &stash.stash_sha).await?;
    Ok(())
}

pub async fn checkout_with_strategy(
    git: &Git,
    repository: &Repository,
    checkout: &StrategicCheckout,
    sender: ProgressSender,
) -> Result<(), StateError> {
    match checkout.strategy {
        UncommittedChangesStrategy::StashOnCurrentBranch => {
            if let (Tip::Valid(current), true) = (&checkout.tip, checkout.has_changes) {
                let name = current.name.as_str();
                stash_and_drop_previous_entry(git, repository, name, &checkout.untracked).await?;
            }
            let remote = checkout.remote.as_ref();
            switch_branch(git, repository, &checkout.branch, remote, sender).await?;
            Ok(())
        }
        UncommittedChangesStrategy::MoveToNewBranch => {
            checkout_bringing_changes(git, repository, checkout, sender).await
        }
        UncommittedChangesStrategy::AskForConfirmation => {
            let remote = checkout.remote.as_ref();
            switch_branch(git, repository, &checkout.branch, remote, sender).await?;
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests;
