use desktop_models::Repository;
use gpui_kit::{AppContext, Context};

use super::RepositoryState;
use crate::{
    CommitMode, CommitOptions, PushAfterCommit, Services, commit_options::store_push_after_commit,
    load_push_after_commit,
};

pub(super) fn stored_commit_options(repository: &Repository, services: &Services) -> CommitOptions {
    let push = load_push_after_commit(&services.storage, repository).unwrap_or_else(|error| {
        log::error!("cannot read the push after commit preference: {error}");
        PushAfterCommit::Disabled
    });
    CommitOptions::default().with_push_after_commit(push)
}

impl RepositoryState {
    pub const fn commit_options(&self) -> CommitOptions {
        self.commit_options
    }

    pub fn set_commit_options(&mut self, options: CommitOptions, cx: &mut Context<'_, Self>) {
        if self.is_committing || self.commit_options == options {
            return;
        }
        self.commit_options = options;
        cx.notify();
    }

    pub fn toggle_skip_commit_hooks(&mut self, cx: &mut Context<'_, Self>) {
        let options = self.commit_options.with_hooks_toggled();
        self.set_commit_options(options, cx);
    }

    pub fn toggle_sign_off(&mut self, cx: &mut Context<'_, Self>) {
        let options = self.commit_options.with_sign_off_toggled();
        self.set_commit_options(options, cx);
    }

    pub fn toggle_allow_empty_commit(&mut self, cx: &mut Context<'_, Self>) {
        let options = self.commit_options.with_empty_commit_toggled();
        self.set_commit_options(options, cx);
    }

    pub fn can_push_after_commit(&self) -> bool {
        !self.is_committing && self.is_ordinary_commit()
    }

    pub(super) fn is_ordinary_commit(&self) -> bool {
        self.conflict_state().is_none()
            && self.commit_mode() == CommitMode::NewCommit
            && !self.repository.is_tutorial_repository
    }

    pub fn toggle_push_after_commit(&mut self, cx: &mut Context<'_, Self>) {
        if !self.can_push_after_commit() {
            return;
        }
        let push = self.commit_options.push_after_commit.toggled();
        self.commit_options = self.commit_options.with_push_after_commit(push);
        cx.notify();
        let storage = self.services.storage.clone();
        let repository = self.repository.clone();
        cx.background_spawn(async move {
            if let Err(error) = store_push_after_commit(&storage, &repository, push) {
                log::error!("cannot save the push after commit preference: {error}");
            }
        })
        .detach();
    }
}
