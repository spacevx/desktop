use std::future::Future;

use desktop_models::{CheckoutProgress, Commit, CommitOneLine, ProgressStep};
use gpui_kit::{AppContext, Context, Task};

use super::{RepositorySection, RepositoryState};
use crate::{
    CommitMode, StateError, WorkingDirectory, checkout_detached_commit, is_checked_out,
    reset_to_commit, restored_commit_message, revert_commit_changes, undo_commit,
};

#[derive(Default)]
pub(super) struct CommitWork {
    commit_to_amend: Option<Commit>,
    message_revision: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MessageRestore {
    Restore,
    Keep,
}

impl RepositoryState {
    pub const fn commit_to_amend(&self) -> Option<&Commit> {
        self.commits.commit_to_amend.as_ref()
    }

    pub const fn commit_message_revision(&self) -> u64 {
        self.commits.message_revision
    }

    pub const fn commit_mode(&self) -> CommitMode {
        match self.commits.commit_to_amend {
            Some(_) => CommitMode::Amend,
            None => CommitMode::NewCommit,
        }
    }

    pub fn working_directory(&self) -> WorkingDirectory {
        WorkingDirectory::of_file_count(self.changes.working_directory().files().len())
    }

    fn restore_commit_message(&mut self, commit: &Commit) {
        self.commit_message = restored_commit_message(commit);
        self.restore_co_authors_from(commit);
        self.commits.message_revision = self.commits.message_revision.wrapping_add(1);
    }

    pub fn start_amending(&mut self, commit: Commit, cx: &mut Context<'_, Self>) {
        self.select_section(RepositorySection::Changes, cx);
        self.restore_commit_message(&commit);
        self.commits.commit_to_amend = Some(commit);
        cx.notify();
    }

    pub fn stop_amending(&mut self, cx: &mut Context<'_, Self>) {
        if self.commits.commit_to_amend.take().is_some() {
            cx.notify();
        }
    }

    pub(super) fn finish_amending(&mut self) {
        self.commits.commit_to_amend = None;
    }

    fn run_commit_operation(
        restore: MessageRestore,
        commit: Commit,
        work: impl Future<Output = Result<(), StateError>> + Send + 'static,
        cx: &mut Context<'_, Self>,
    ) -> Task<()> {
        let work = cx.background_spawn(work);
        cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |this, cx| {
                match result {
                    Ok(()) if restore == MessageRestore::Restore => {
                        this.restore_commit_message(&commit);
                    }
                    Ok(()) => {}
                    Err(error) => Self::report(error, cx),
                }
                this.refresh(cx);
                cx.notify();
            })
            .ok();
        })
    }

    pub fn undo_commit(&mut self, commit: Commit, cx: &mut Context<'_, Self>) -> Task<()> {
        self.select_section(RepositorySection::Changes, cx);
        let git = self.services.git.clone();
        let repository = self.repository.clone();
        let target = commit.clone();
        let work = async move { undo_commit(&git, &repository, &target).await };
        Self::run_commit_operation(MessageRestore::Restore, commit, work, cx)
    }

    pub fn reset_to_commit(&mut self, commit: Commit, cx: &mut Context<'_, Self>) -> Task<()> {
        self.select_section(RepositorySection::Changes, cx);
        let git = self.services.git.clone();
        let repository = self.repository.clone();
        let target = commit.clone();
        let work = async move {
            reset_to_commit(&git, &repository, &target).await?;
            Ok(())
        };
        Self::run_commit_operation(MessageRestore::Keep, commit, work, cx)
    }

    pub fn revert_commit(&mut self, commit: Commit, cx: &mut Context<'_, Self>) -> Task<()> {
        let git = self.services.git.clone();
        let repository = self.repository.clone();
        let remote = self.current_remote.clone();
        let target = commit.clone();
        let work = async move {
            revert_commit_changes(&git, &repository, &target, remote.as_ref()).await?;
            Ok(())
        };
        Self::run_commit_operation(MessageRestore::Keep, commit, work, cx)
    }

    pub fn checkout_commit(
        &mut self,
        commit: CommitOneLine,
        cx: &mut Context<'_, Self>,
    ) -> Task<()> {
        if self.checkout_progress.is_some() || is_checked_out(&self.tip, &commit) {
            return Task::ready(());
        }
        self.checkout_progress = Some(CheckoutProgress {
            step: ProgressStep::default(),
            target: commit.sha.short().to_owned(),
        });
        cx.notify();
        let git = self.services.git.clone();
        let repository = self.repository.clone();
        let remote = self.current_remote.clone();
        let (sender, receiver) = async_channel::unbounded();
        let work = cx.background_spawn(async move {
            checkout_detached_commit(&git, &repository, &commit, remote.as_ref(), sender).await
        });
        Self::follow_checkout_progress(receiver, cx);
        cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |this, cx| {
                this.checkout_progress = None;
                if let Err(error) = result {
                    Self::report(error, cx);
                }
                this.refresh(cx);
                cx.notify();
            })
            .ok();
        })
    }
}
