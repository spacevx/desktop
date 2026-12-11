mod deletion;

use std::path::PathBuf;

use desktop_git::AddWorktreeOptions;
use desktop_models::WorktreeEntry;
use desktop_storage::preferences;
use gpui_kit::{AppContext, Context, Entity, Task};

use super::AppState;
use crate::{
    DeferredCheckout, DeleteWorktreeOptions, Popup, RepositoryState, StateError, Storage,
    WorktreeChange, WorktreePopup, WorktreePresence, add_worktree_and_switch, move_worktree_folder,
    switch_worktree,
};

type SwitchWork = (Task<Result<WorktreeChange, StateError>>, Vec<WorktreeEntry>);

const CONFIRM_WORKTREE_REMOVAL_KEY: &str = "confirmWorktreeRemoval";
const BUSY_RENAME: &str = "The worktree cannot be renamed while an operation is in progress. Please try again once it has finished.";

pub(super) fn is_asking_before_removal(storage: &Storage) -> bool {
    storage
        .run(|database| preferences::get_boolean(database, CONFIRM_WORKTREE_REMOVAL_KEY))
        .unwrap_or_else(|error| {
            log::error!("Could not read the worktree removal confirmation: {error}");
            None
        })
        .unwrap_or(true)
}

fn reply<T: Send + 'static>(
    cx: &Context<'_, AppState>,
    fallback: T,
) -> (async_channel::Sender<T>, Task<T>) {
    let (sender, receiver) = async_channel::bounded(1);
    let task = cx.background_spawn(async move { receiver.recv().await.unwrap_or(fallback) });
    (sender, task)
}

impl AppState {
    fn selected_worktree_repository(
        &self,
        cx: &Context<'_, Self>,
    ) -> Option<desktop_models::Repository> {
        let selected = self.selected_repository()?;
        Some(selected.read(cx).repository().clone())
    }

    pub(super) fn apply_worktree_change(
        &mut self,
        change: WorktreeChange,
        seed: Vec<WorktreeEntry>,
        cx: &mut Context<'_, Self>,
    ) -> Entity<RepositoryState> {
        let repository = change.repository;
        let id = repository.id;
        if id == change.previous_id {
            self.tracked.remove(&id);
        }
        match self.repositories.iter_mut().find(|known| known.id == id) {
            Some(known) => *known = repository.clone(),
            None => self.repositories.push(repository.clone()),
        }
        self.repositories
            .sort_by_cached_key(|known| known.display_name().to_lowercase());
        let state = self.track(repository, cx);
        state.update(cx, |state, cx| state.set_worktrees(seed, cx));
        self.select_repository(id, cx);
        state
    }

    fn worktree_switch_work(
        &self,
        worktree_path: PathBuf,
        cx: &Context<'_, Self>,
    ) -> Option<SwitchWork> {
        let selected = self.selected_repository()?.read(cx);
        let repository = selected.repository().clone();
        let seed = selected.worktrees().to_vec();
        let git = self.services.git.clone();
        let storage = self.services.storage.clone();
        let work = cx.background_spawn(async move {
            switch_worktree(&git, &storage, &repository, &worktree_path).await
        });
        Some((work, seed))
    }

    pub fn switch_worktree(
        &mut self,
        worktree: WorktreeEntry,
        cx: &mut Context<'_, Self>,
    ) -> Task<()> {
        let Some((work, seed)) = self.worktree_switch_work(worktree.path, cx) else {
            return Task::ready(());
        };
        cx.spawn(async move |this, cx| {
            let outcome = work.await;
            this.update(cx, |this, cx| match outcome {
                Ok(change) => {
                    this.apply_worktree_change(change, seed, cx);
                }
                Err(error) => this.report_error(error, cx),
            })
            .ok();
        })
    }

    pub fn add_worktree(
        &mut self,
        path: PathBuf,
        options: AddWorktreeOptions,
        cx: &mut Context<'_, Self>,
    ) -> Task<bool> {
        let (sender, task) = reply(cx, false);
        let Some(selected) = self.selected_repository() else {
            return task;
        };
        let selected = selected.read(cx);
        let repository = selected.repository().clone();
        let seed = selected.worktrees().to_vec();
        let git = self.services.git.clone();
        let storage = self.services.storage.clone();
        let work = cx.background_spawn(async move {
            add_worktree_and_switch(&git, &storage, &repository, &path, &options).await
        });
        cx.spawn(async move |this, cx| {
            let outcome = work.await;
            let is_created = this
                .update(cx, |this, cx| match outcome {
                    Ok(change) => {
                        this.apply_worktree_change(change, seed, cx);
                        true
                    }
                    Err(error) => {
                        this.report_error(error, cx);
                        false
                    }
                })
                .unwrap_or(false);
            sender.try_send(is_created).ok();
        })
        .detach();
        task
    }

    pub fn request_delete_worktree(
        &mut self,
        path: PathBuf,
        checkout: Option<DeferredCheckout>,
        cx: &mut Context<'_, Self>,
    ) {
        let is_missing = self.selected_repository().is_some_and(|selected| {
            selected
                .read(cx)
                .worktrees()
                .iter()
                .any(|worktree| worktree.path == path && worktree.is_prunable)
        });
        let presence = if is_missing {
            WorktreePresence::Missing
        } else {
            WorktreePresence::OnDisk
        };
        let options = DeleteWorktreeOptions {
            presence,
            checkout,
            ..DeleteWorktreeOptions::default()
        };
        let storage = self.services.storage.clone();
        let asking = cx.background_spawn(async move { is_asking_before_removal(&storage) });
        cx.spawn(async move |this, cx| {
            let is_asking = asking.await;
            this.update(cx, |this, cx| {
                if is_asking || options.is_missing() {
                    let popup = WorktreePopup::Delete { path, options };
                    this.show_popup(Popup::Worktree(Box::new(popup)), cx);
                } else {
                    this.delete_worktree(path, options, cx).detach();
                }
            })
            .ok();
        })
        .detach();
    }

    pub fn set_confirm_worktree_removal(&self, is_asking: bool, cx: &Context<'_, Self>) {
        self.persist(cx, move |storage| {
            storage.run(|database| {
                preferences::set_boolean(database, CONFIRM_WORKTREE_REMOVAL_KEY, is_asking)
            })
        });
    }

    fn is_selected_repository_busy(&self, cx: &Context<'_, Self>) -> bool {
        self.selected_repository().is_some_and(|selected| {
            let selected = selected.read(cx);
            selected.is_committing()
                || selected.network_activity().is_some()
                || selected.checkout_progress().is_some()
        })
    }

    pub fn move_worktree(
        &mut self,
        path: PathBuf,
        new_path: PathBuf,
        cx: &mut Context<'_, Self>,
    ) -> Task<bool> {
        let (sender, task) = reply(cx, false);
        let Some(repository) = self.selected_worktree_repository(cx) else {
            return task;
        };
        if repository.path.as_path() == path && self.is_selected_repository_busy(cx) {
            self.report_error(StateError::Message(BUSY_RENAME.to_owned()), cx);
            return task;
        }
        let git = self.services.git.clone();
        let storage = self.services.storage.clone();
        let work = cx.background_spawn(async move {
            move_worktree_folder(&git, &storage, &repository, &path, &new_path).await
        });
        cx.spawn(async move |this, cx| {
            let outcome = work.await;
            let is_moved = this
                .update(cx, |this, cx| this.finish_moving(outcome, cx))
                .unwrap_or(false);
            sender.try_send(is_moved).ok();
        })
        .detach();
        task
    }

    fn finish_moving(
        &mut self,
        outcome: Result<Option<desktop_models::Repository>, StateError>,
        cx: &mut Context<'_, Self>,
    ) -> bool {
        let moved = match outcome {
            Ok(moved) => moved,
            Err(error) => {
                self.report_error(error, cx);
                return false;
            }
        };
        let Some(selected) = self.selected_repository().cloned() else {
            return true;
        };
        match moved {
            Some(repository) => {
                if let Some(known) = self
                    .repositories
                    .iter_mut()
                    .find(|known| known.id == repository.id)
                {
                    known.clone_from(&repository);
                }
                selected.update(cx, |state, cx| state.relocate(repository, cx));
                cx.notify();
            }
            None => selected.update(cx, RepositoryState::refresh_worktrees),
        }
        true
    }
}
