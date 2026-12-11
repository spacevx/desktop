use std::collections::BTreeMap;

use desktop_git::{get_all_tags, get_branch_ahead_behind};
use desktop_models::{Branch, BranchKind, BranchName, CommitSha};
use gpui_kit::{AppContext, Context, Task};

use super::{RepositoryEvent, RepositoryState};
use crate::{
    BranchCreation, BranchDeletion, BranchPopup, Popup, RemoteBranchPresence, StateError,
    UpstreamDeletion, branch_to_checkout_after_delete, create_branch_from, create_tag_to_push,
    delete_branch, delete_tag_to_push, rename_branch_with_stash, stored_tags_to_push,
};

impl RepositoryState {
    pub fn find_branch(&self, name: &str) -> Option<&Branch> {
        self.branches
            .iter()
            .find(|branch| branch.name.as_str() == name)
    }

    pub const fn remote_branch_presence(&self) -> RemoteBranchPresence {
        match self.ahead_behind {
            Some(_) => RemoteBranchPresence::Exists,
            None => RemoteBranchPresence::Missing,
        }
    }

    fn finish_branch_operation(
        &mut self,
        result: Result<(), StateError>,
        cx: &mut Context<'_, Self>,
    ) {
        if let Err(error) = result {
            Self::report(error, cx);
        }
        self.refresh(cx);
    }

    pub fn create_branch(
        &mut self,
        creation: BranchCreation,
        cx: &mut Context<'_, Self>,
    ) -> Task<()> {
        let git = self.services.git.clone();
        let repository = self.repository.clone();
        let work =
            cx.background_spawn(
                async move { create_branch_from(&git, &repository, &creation).await },
            );
        cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |this, cx| match result {
                Ok(created) => {
                    this.refresh(cx);
                    if let Some(branch) = created {
                        this.checkout_branch(branch, cx);
                    }
                }
                Err(error) => Self::report(error, cx),
            })
            .ok();
        })
    }

    pub fn rename_branch(
        &mut self,
        branch: Branch,
        new_name: BranchName,
        cx: &mut Context<'_, Self>,
    ) -> Task<()> {
        let git = self.services.git.clone();
        let repository = self.repository.clone();
        let work = cx.background_spawn(async move {
            rename_branch_with_stash(&git, &repository, &branch, &new_name).await
        });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |this, cx| this.finish_branch_operation(result, cx))
                .ok();
        })
    }

    pub fn request_branch_deletion(&mut self, branch: Branch, cx: &mut Context<'_, Self>) {
        if branch.kind == BranchKind::Remote {
            let popup = BranchPopup::DeleteRemoteBranch { branch };
            cx.emit(RepositoryEvent::ShowPopup(Box::new(Popup::Branches(
                Box::new(popup),
            ))));
            return;
        }
        let git = self.services.git.clone();
        let repository = self.repository.clone();
        let local = branch.clone();
        let work =
            cx.background_spawn(
                async move { get_branch_ahead_behind(&git, &repository, &local).await },
            );
        cx.spawn(async move |this, cx| {
            let remote = match work.await {
                Ok(Some(_)) => RemoteBranchPresence::Exists,
                Ok(None) => RemoteBranchPresence::Missing,
                Err(error) => {
                    log::warn!("Could not compare the branch with its upstream: {error}");
                    RemoteBranchPresence::Missing
                }
            };
            let popup = BranchPopup::DeleteBranch { branch, remote };
            this.update(cx, |_, cx| {
                cx.emit(RepositoryEvent::ShowPopup(Box::new(Popup::Branches(
                    Box::new(popup),
                ))));
            })
            .ok();
        })
        .detach();
    }

    pub fn delete_branch(
        &mut self,
        branch: Branch,
        upstream: UpstreamDeletion,
        cx: &mut Context<'_, Self>,
    ) -> Task<()> {
        let checkout_first = match branch.kind {
            BranchKind::Remote => Ok(None),
            BranchKind::Local => branch_to_checkout_after_delete(
                &branch,
                &self.tip,
                self.default_branch.as_ref(),
                &[],
            ),
        };
        let checkout_first = match checkout_first {
            Ok(checkout_first) => checkout_first,
            Err(error) => {
                Self::report(error, cx);
                return Task::ready(());
            }
        };
        let deletion = BranchDeletion {
            branch,
            upstream,
            checkout_first,
            current_remote: self.current_remote.clone(),
            remotes: self.remotes.clone(),
        };
        let git = self.services.git.clone();
        let repository = self.repository.clone();
        let work =
            cx.background_spawn(async move { delete_branch(&git, &repository, &deletion).await });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |this, cx| this.finish_branch_operation(result, cx))
                .ok();
        })
    }

    pub fn create_tag(
        &mut self,
        name: String,
        target: CommitSha,
        cx: &mut Context<'_, Self>,
    ) -> Task<()> {
        let git = self.services.git.clone();
        let storage = self.services.storage.clone();
        let repository = self.repository.clone();
        let work = cx.background_spawn(async move {
            create_tag_to_push(&git, &storage, &repository, &name, target.as_str()).await
        });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |this, cx| this.finish_branch_operation(result, cx))
                .ok();
        })
    }

    pub fn tags_to_push(&self) -> Vec<String> {
        stored_tags_to_push(&self.services.storage, self.repository.id).unwrap_or_else(|error| {
            log::warn!("Could not read the tags to push: {error}");
            Vec::new()
        })
    }

    pub fn delete_tag(&mut self, name: String, cx: &mut Context<'_, Self>) -> Task<()> {
        let git = self.services.git.clone();
        let storage = self.services.storage.clone();
        let repository = self.repository.clone();
        let work = cx.background_spawn(async move {
            delete_tag_to_push(&git, &storage, &repository, &name).await
        });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |this, cx| this.finish_branch_operation(result, cx))
                .ok();
        })
    }

    pub fn load_local_tags(
        &self,
        cx: &mut Context<'_, Self>,
    ) -> Task<Option<BTreeMap<String, CommitSha>>> {
        let git = self.services.git.clone();
        let repository = self.repository.clone();
        cx.background_spawn(async move {
            get_all_tags(&git, &repository)
                .await
                .inspect_err(|error| log::warn!("Could not list the tags: {error}"))
                .ok()
        })
    }
}
