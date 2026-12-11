use std::time::Duration;

use desktop_git::{ChangesetData, GitError};
use desktop_models::{Commit, CommitSha, CommittedFileChange, Diff};
use gpui_kit::{AppContext, Context, Task};

use super::RepositoryState;
use crate::{
    HistoryBatch, HistoryGeneration, HistoryReload, HistoryState, LocalHistory, NextBatch,
    SelectionChange, is_contiguous, load_commit_changeset, load_commit_file_diff, load_history,
    load_next_batch, tip_sha,
};

const CHANGED_FILES_DELAY: Duration = Duration::from_millis(200);

#[derive(Default)]
pub(super) struct HistoryWork {
    state: HistoryState,
    load_task: Option<Task<()>>,
    batch_task: Option<Task<()>>,
    changeset_task: Option<Task<()>>,
    diff_task: Option<Task<()>>,
}

impl RepositoryState {
    pub const fn history(&self) -> &HistoryState {
        &self.history.state
    }

    pub(super) fn refresh_history(&mut self, cx: &mut Context<'_, Self>) {
        let reload = if self.compare.shows_comparison() {
            HistoryReload::LocalCommitsOnly
        } else {
            self.history.state.reload_for(tip_sha(&self.tip))
        };
        let git = self.services.git.clone();
        let repository = self.repository.clone();
        let tip = self.tip.clone();
        let load =
            cx.background_spawn(async move { load_history(&git, &repository, &tip, reload).await });
        self.history.load_task = Some(cx.spawn(async move |this, cx| {
            let result = load.await;
            this.update(cx, |this, cx| this.finish_history_load(result, cx))
                .ok();
        }));
    }

    fn finish_history_load(
        &mut self,
        result: Result<HistoryBatch, GitError>,
        cx: &mut Context<'_, Self>,
    ) {
        self.history.load_task = None;
        let batch = match result {
            Ok(batch) => batch,
            Err(error) => return Self::report(error, cx),
        };
        self.history.state.set_local_commits(batch.local_commits);
        if let Some(commits) = batch.commits {
            self.history.batch_task = None;
            let change = self.history.state.replace_commits(batch.tip, commits);
            if change == SelectionChange::Changed {
                self.load_selected_changeset(Duration::ZERO, cx);
            }
        }
        cx.notify();
    }

    pub(super) fn show_compared_commits(
        &mut self,
        commits: Vec<Commit>,
        cx: &mut Context<'_, Self>,
    ) {
        self.history.load_task = None;
        self.history.batch_task = None;
        if self.history.state.show_comparison(commits) == SelectionChange::Changed {
            self.load_selected_changeset(Duration::ZERO, cx);
        }
        cx.notify();
    }

    pub fn load_next_commit_batch(&mut self, cx: &mut Context<'_, Self>) {
        let state = &self.history.state;
        if self.history.batch_task.is_some() || !state.has_loaded() || !state.has_more() {
            return;
        }
        let branch = self
            .tip
            .branch()
            .filter(|_| state.last_commit_is_local())
            .cloned();
        let known = state.local_commit_shas().to_vec();
        let loaded = state.commit_shas().len();
        let generation = state.generation();
        let git = self.services.git.clone();
        let repository = self.repository.clone();
        let load = cx.background_spawn(async move {
            let local = branch.as_ref().map(|branch| LocalHistory {
                branch,
                known: &known,
            });
            load_next_batch(&git, &repository, local, loaded).await
        });
        self.history.batch_task = Some(cx.spawn(async move |this, cx| {
            let result = load.await;
            this.update(cx, |this, cx| this.finish_batch(generation, result, cx))
                .ok();
        }));
    }

    fn finish_batch(
        &mut self,
        generation: HistoryGeneration,
        result: Result<NextBatch, GitError>,
        cx: &mut Context<'_, Self>,
    ) {
        self.history.batch_task = None;
        let commits = match result {
            Ok(NextBatch::Local(commits)) => self.history.state.append_local_commits(commits),
            Ok(NextBatch::Head(commits)) => commits,
            Err(error) => return Self::report(error, cx),
        };
        if self.history.state.append_commits(generation, commits) {
            cx.notify();
        }
    }

    pub fn select_commit_rows(&mut self, rows: &[usize], cx: &mut Context<'_, Self>) {
        let state = &self.history.state;
        let shas: Vec<CommitSha> = rows
            .iter()
            .filter_map(|row| state.commit_shas().get(*row).cloned())
            .collect();
        if shas.is_empty() {
            return;
        }
        let change = self.history.state.select_commits(shas, is_contiguous(rows));
        if change == SelectionChange::Changed {
            self.load_selected_changeset(CHANGED_FILES_DELAY, cx);
            cx.notify();
        }
    }

    fn load_selected_changeset(&mut self, delay: Duration, cx: &mut Context<'_, Self>) {
        self.history.diff_task = None;
        let selection = self.history.state.selection();
        if !selection.can_show_diff() {
            self.history.changeset_task = None;
            return;
        }
        let shas = selection.shas().to_vec();
        let ordered = self.history.state.ordered_selection();
        let git = self.services.git.clone();
        let repository = self.repository.clone();
        let timer = cx.background_executor().timer(delay);
        self.history.changeset_task = Some(cx.spawn(async move |this, cx| {
            timer.await;
            let load = cx.background_spawn(async move {
                load_commit_changeset(&git, &repository, &ordered).await
            });
            let result = load.await;
            this.update(cx, |this, cx| this.finish_changeset(&shas, result, cx))
                .ok();
        }));
    }

    fn finish_changeset(
        &mut self,
        shas: &[CommitSha],
        result: Result<ChangesetData, GitError>,
        cx: &mut Context<'_, Self>,
    ) {
        self.history.changeset_task = None;
        match result {
            Ok(changeset) => {
                if let Some(file) = self.history.state.apply_changeset(shas, changeset) {
                    self.load_commit_file_diff(file, cx);
                }
                cx.notify();
            }
            Err(error) => Self::report(error, cx),
        }
    }

    pub fn select_commit_file(&mut self, file: CommittedFileChange, cx: &mut Context<'_, Self>) {
        let is_same = self
            .history
            .state
            .selection()
            .file()
            .is_some_and(|selected| selected.id() == file.id());
        if is_same || !self.history.state.select_file(file.clone()) {
            return;
        }
        self.load_commit_file_diff(file, cx);
        cx.notify();
    }

    fn load_commit_file_diff(&mut self, file: CommittedFileChange, cx: &mut Context<'_, Self>) {
        let selection = self.history.state.selection();
        if !selection.can_show_diff() {
            self.history.diff_task = None;
            return;
        }
        let shas = selection.shas().to_vec();
        let ordered = self.history.state.ordered_selection();
        let git = self.services.git.clone();
        let repository = self.repository.clone();
        let file_id = file.id();
        let load = cx.background_spawn(async move {
            load_commit_file_diff(&git, &repository, &file, &ordered).await
        });
        self.history.diff_task = Some(cx.spawn(async move |this, cx| {
            let result = load.await;
            this.update(cx, |this, cx| {
                this.finish_commit_file_diff(&shas, &file_id, result, cx);
            })
            .ok();
        }));
    }

    fn finish_commit_file_diff(
        &mut self,
        shas: &[CommitSha],
        file_id: &str,
        result: Result<Diff, GitError>,
        cx: &mut Context<'_, Self>,
    ) {
        self.history.diff_task = None;
        match result {
            Ok(diff) => {
                if self.history.state.apply_diff(shas, file_id, diff) {
                    cx.notify();
                }
            }
            Err(error) => Self::report(error, cx),
        }
    }
}
