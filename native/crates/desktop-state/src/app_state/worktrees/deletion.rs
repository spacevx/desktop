use std::path::{Path, PathBuf};

use desktop_git::list_worktrees;
use desktop_models::{Repository, WorktreeEntry};
use gpui_kit::{AsyncApp, Context, Entity, Task, WeakEntity};

use crate::{
    AppState, DeferredCheckout, DeleteWorktreeOptions, Popup, RepositoryState, Services,
    StateError, WorktreeFailure, WorktreePopup, delete_worktree_folder, is_still_missing,
    main_and_current, switch_worktree,
};

#[derive(Clone)]
struct Deletion {
    path: PathBuf,
    options: DeleteWorktreeOptions,
    services: Services,
    original: Option<WorktreeEntry>,
}

enum Removal {
    CameBack(Vec<WorktreeEntry>),
    Removed(Vec<WorktreeEntry>),
    Failed(StateError),
}

fn left_in_place(path: &Path) -> StateError {
    let name = path
        .file_name()
        .map_or_default(|name| name.to_string_lossy().into_owned());
    StateError::Message(format!(
        "The worktree {name} is available again and was left in place."
    ))
}

async fn remove(deletion: &Deletion, repository: &Repository) -> Removal {
    let git = &deletion.services.git;
    let removed = delete_worktree_folder(git, repository, &deletion.path, deletion.options.removal);
    if let Err(error) = removed.await {
        return Removal::Failed(error);
    }
    let remaining = list_worktrees(git, repository.path.as_path()).await;
    Removal::Removed(remaining.unwrap_or_else(|error| {
        log::error!("Failed to refresh worktrees: {error}");
        Vec::new()
    }))
}

async fn check_missing(
    deletion: &Deletion,
    repository: &Repository,
) -> Result<Option<Removal>, StateError> {
    let git = &deletion.services.git;
    if is_still_missing(git, repository, &deletion.path).await? {
        return Ok(None);
    }
    Ok(Some(Removal::CameBack(
        list_worktrees(git, repository.path.as_path()).await?,
    )))
}

fn repository_of(state: &Entity<RepositoryState>, cx: &AsyncApp) -> Repository {
    state.read_with(cx, |state, _| state.repository().clone())
}

async fn leave_current(
    this: &WeakEntity<AppState>,
    state: Entity<RepositoryState>,
    deletion: &mut Deletion,
    cx: &mut AsyncApp,
) -> Result<Entity<RepositoryState>, StateError> {
    let repository = repository_of(&state, cx);
    if repository.path.as_path() != deletion.path {
        return Ok(state);
    }
    let git = deletion.services.git.clone();
    let storage = deletion.services.storage.clone();
    let work = cx.background_executor().spawn(async move {
        let (main, current) = main_and_current(&git, &repository).await?;
        let change = switch_worktree(&git, &storage, &repository, &main.path).await?;
        Ok::<_, StateError>((change, current))
    });
    let (change, current) = work.await?;
    let seed = state.read_with(cx, |state, _| state.worktrees().to_vec());
    let switched = this
        .update(cx, |this, cx| this.apply_worktree_change(change, seed, cx))
        .map_err(|error| StateError::Message(error.to_string()))?;
    deletion.original = current;
    Ok(switched)
}

async fn run(
    this: WeakEntity<AppState>,
    state: Entity<RepositoryState>,
    mut deletion: Deletion,
    cx: &mut AsyncApp,
) -> Result<(), StateError> {
    if deletion.options.is_missing() {
        let repository = repository_of(&state, cx);
        let probe = deletion.clone();
        let checked = cx
            .background_executor()
            .spawn(async move { check_missing(&probe, &repository).await });
        if let Some(came_back) = checked.await? {
            return finish(&this, &state, came_back, deletion, cx);
        }
    }
    let state = leave_current(&this, state, &mut deletion, cx).await?;
    let repository = repository_of(&state, cx);
    let probe = deletion.clone();
    let removal = cx
        .background_executor()
        .spawn(async move { remove(&probe, &repository).await })
        .await;
    finish(&this, &state, removal, deletion, cx)
}

fn finish(
    this: &WeakEntity<AppState>,
    state: &Entity<RepositoryState>,
    removal: Removal,
    deletion: Deletion,
    cx: &mut AsyncApp,
) -> Result<(), StateError> {
    this.update(cx, |this, cx| match removal {
        Removal::Failed(error) => this.show_delete_failure(deletion, &error, cx),
        Removal::CameBack(worktrees) => {
            if deletion.options.checkout.is_none() {
                this.report_error(left_in_place(&deletion.path), cx);
            }
            checkout_after_removal(state, worktrees, deletion.options.checkout, cx);
        }
        Removal::Removed(worktrees) => {
            checkout_after_removal(state, worktrees, deletion.options.checkout, cx);
        }
    })
    .map_err(|error| StateError::Message(error.to_string()))
}

fn checkout_after_removal(
    state: &Entity<RepositoryState>,
    worktrees: Vec<WorktreeEntry>,
    checkout: Option<DeferredCheckout>,
    cx: &mut Context<'_, AppState>,
) {
    state.update(cx, |state, cx| {
        state.set_worktrees(worktrees, cx);
        if let Some(checkout) = checkout {
            state.checkout_branch_with(checkout.branch, checkout.strategy, cx);
        }
    });
}

impl AppState {
    fn show_delete_failure(
        &mut self,
        deletion: Deletion,
        error: &StateError,
        cx: &mut Context<'_, Self>,
    ) {
        self.popups
            .retain(|popup| !matches!(popup, Popup::Worktree(worktree) if worktree.is_deletion()));
        let popup = WorktreePopup::DeleteFailed {
            path: deletion.path,
            options: deletion.options,
            failure: WorktreeFailure::from(error),
            original: deletion.original.map(Box::new),
        };
        self.show_popup(Popup::Worktree(Box::new(popup)), cx);
    }

    pub fn delete_worktree(
        &mut self,
        path: PathBuf,
        options: DeleteWorktreeOptions,
        cx: &mut Context<'_, Self>,
    ) -> Task<()> {
        let Some(state) = self.selected_repository().cloned() else {
            return Task::ready(());
        };
        let deletion = Deletion {
            path,
            options,
            services: self.services.clone(),
            original: None,
        };
        cx.spawn(async move |this, cx| {
            if let Err(error) = run(this.clone(), state, deletion, cx).await {
                this.update(cx, |this, cx| this.report_error(error, cx))
                    .ok();
            }
        })
    }
}
