use std::path::Path;

use desktop_git::list_worktrees;
use desktop_models::{Branch, Repository, WorktreeEntry};
use gpui_kit::{AppContext, Context, Task};

use super::RepositoryState;
use crate::{AppState, DeferredCheckout, UncommittedChangesStrategy, current_worktree};

#[derive(Default)]
pub(super) struct WorktreeSlot {
    worktrees: Vec<WorktreeEntry>,
    task: Option<Task<()>>,
}

impl RepositoryState {
    pub fn worktrees(&self) -> &[WorktreeEntry] {
        &self.worktrees.worktrees
    }

    pub fn current_worktree(&self) -> Option<&WorktreeEntry> {
        current_worktree(&self.worktrees.worktrees, self.repository.path.as_path())
    }

    pub fn refresh_worktrees(&mut self, cx: &mut Context<'_, Self>) {
        let git = self.services.git.clone();
        let path = self.repository.path.as_path().to_path_buf();
        let load = cx.background_spawn(async move { list_worktrees(&git, &path).await });
        self.worktrees.task = Some(cx.spawn(async move |this, cx| {
            let result = load.await;
            this.update(cx, |this, cx| match result {
                Ok(worktrees) => this.set_worktrees(worktrees, cx),
                Err(error) => log::error!("Failed to refresh worktrees: {error}"),
            })
            .ok();
        }));
    }

    pub fn set_worktrees(&mut self, worktrees: Vec<WorktreeEntry>, cx: &mut Context<'_, Self>) {
        if self.worktrees.worktrees != worktrees {
            self.worktrees.worktrees = worktrees;
            cx.notify();
        }
    }

    pub(crate) fn relocate(&mut self, repository: Repository, cx: &mut Context<'_, Self>) {
        self.repository = repository;
        self.refresh(cx);
    }

    pub(super) fn redirect_checkout_to_worktree(
        &self,
        branch: &Branch,
        strategy: Option<UncommittedChangesStrategy>,
        cx: &mut Context<'_, Self>,
    ) -> bool {
        let path: &Path = self.repository.path.as_path();
        let holder = self.worktrees.worktrees.iter().find(|worktree| {
            worktree.branch.as_deref() == Some(branch.reference.as_str()) && worktree.path != path
        });
        let Some(holder) = holder.cloned() else {
            return false;
        };
        let checkout = DeferredCheckout {
            branch: branch.clone(),
            strategy,
        };
        cx.defer(move |cx| {
            AppState::global(cx).update(cx, |state, cx| {
                if holder.is_prunable {
                    state.request_delete_worktree(holder.path, Some(checkout), cx);
                } else {
                    state.switch_worktree(holder, cx).detach();
                }
            });
        });
        true
    }
}
