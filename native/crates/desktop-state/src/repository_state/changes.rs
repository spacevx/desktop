use desktop_git::GitError;
use desktop_models::{CommitContext, Diff, DiffSelection};
use gpui_kit::{AppContext, Context};

use super::{CommitMessage, RepositoryEvent, RepositoryState};
use crate::{
    DiffOptions,
    hook_events::{CommitJob, commit_changes_observed},
    load_changes_diff,
};

impl RepositoryState {
    pub fn select_files(&mut self, ids: Vec<String>, cx: &mut Context<'_, Self>) {
        if self.hide_stash_view() {
            cx.notify();
        }
        if self.changes.selected_file_ids() == ids.as_slice() {
            return;
        }
        self.changes.select_files(ids);
        self.load_selected_diff(cx);
        cx.notify();
    }

    pub fn set_file_included(&mut self, id: &str, is_included: bool, cx: &mut Context<'_, Self>) {
        if self.changes.set_file_included(id, is_included) {
            cx.notify();
        }
    }

    pub fn set_file_selection(
        &mut self,
        id: &str,
        selection: DiffSelection,
        cx: &mut Context<'_, Self>,
    ) {
        if self.changes.set_file_selection(id, selection) {
            cx.notify();
        }
    }

    pub fn set_all_included(&mut self, is_included: bool, cx: &mut Context<'_, Self>) {
        self.changes.set_all_included(is_included);
        cx.notify();
    }

    pub fn set_commit_message(&mut self, message: CommitMessage, cx: &mut Context<'_, Self>) {
        if self.commit_message != message {
            self.commit_message = message;
            cx.notify();
        }
    }

    pub(super) fn load_selected_diff(&mut self, cx: &mut Context<'_, Self>) {
        let Some(file) = self.changes.selected_file().cloned() else {
            self.diff_task = None;
            return;
        };
        let git = self.services.git.clone();
        let repository = self.repository.clone();
        let whitespace = DiffOptions::get(cx).whitespace;
        let load = cx.background_spawn(async move {
            let diff = load_changes_diff(&git, &repository, &file, whitespace).await;
            (file.id(), diff)
        });
        self.diff_task = Some(cx.spawn(async move |this, cx| {
            let (file_id, result): (String, _) = load.await;
            this.update(cx, |this, cx| this.finish_diff(&file_id, result, cx))
                .ok();
        }));
    }

    fn finish_diff(
        &mut self,
        file_id: &str,
        result: Result<Diff, GitError>,
        cx: &mut Context<'_, Self>,
    ) {
        match result {
            Ok(diff) => {
                if self.changes.apply_diff(file_id, diff) {
                    cx.notify();
                }
                self.load_syntax(cx);
            }
            Err(error) => Self::report(error, cx),
        }
    }

    pub fn commit(&mut self, context: CommitContext, cx: &mut Context<'_, Self>) {
        if self.is_committing {
            return;
        }
        let files = self.changes.included_files();
        let git = self.services.git.clone();
        let repository = self.repository.clone();
        self.is_committing = true;
        let observer = self.observe_commit(cx);
        cx.notify();
        let options = self.commit_options;
        let branch_to_push = self.branch_to_push_after(&context);
        let work = cx.background_spawn(async move {
            let job = CommitJob {
                context: &context,
                files: &files,
                options,
            };
            commit_changes_observed(&git, &repository, job, observer).await
        });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |this, cx| {
                this.finish_commit(result, branch_to_push, cx);
            })
            .ok();
        })
        .detach();
    }

    fn finish_commit(
        &mut self,
        result: Result<String, GitError>,
        branch_to_push: Option<String>,
        cx: &mut Context<'_, Self>,
    ) {
        self.is_committing = false;
        let is_aborted = self.end_commit_observation();
        match result {
            Ok(_) => {
                self.finish_amending();
                self.commit_message = CommitMessage::default();
                cx.emit(RepositoryEvent::Committed);
                self.refresh_after_commit(branch_to_push, cx);
            }
            Err(error) => {
                if !is_aborted {
                    Self::report(error, cx);
                }
                self.refresh(cx);
            }
        }
        cx.notify();
    }
}
