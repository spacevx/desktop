mod loader;
mod selection;

use std::{collections::HashMap, sync::Arc};

use desktop_git::ChangesetData;
use desktop_models::{Commit, CommitSha, CommittedFileChange, Diff};

pub use self::{
    loader::{
        HistoryBatch, HistoryReload, LocalHistory, NextBatch, load_commit_batch,
        load_commit_changeset, load_commit_file_diff, load_history, load_local_commits,
        load_next_batch, tip_sha,
    },
    selection::{CommitSelection, is_contiguous},
};

pub const COMMIT_BATCH_SIZE: usize = 100;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HistoryGeneration(u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectionChange {
    Unchanged,
    Changed,
}

#[derive(Clone, Debug, Default)]
pub struct HistoryState {
    generation: HistoryGeneration,
    tip: Option<CommitSha>,
    commit_shas: Vec<CommitSha>,
    rows: HashMap<CommitSha, usize>,
    commits: HashMap<CommitSha, Arc<Commit>>,
    local_commit_shas: Vec<CommitSha>,
    has_more: bool,
    has_loaded: bool,
    selection: CommitSelection,
}

impl HistoryState {
    pub fn commit_shas(&self) -> &[CommitSha] {
        &self.commit_shas
    }

    pub const fn generation(&self) -> HistoryGeneration {
        self.generation
    }

    pub const fn has_loaded(&self) -> bool {
        self.has_loaded
    }

    pub const fn has_more(&self) -> bool {
        self.has_more
    }

    pub fn commit(&self, sha: &CommitSha) -> Option<&Arc<Commit>> {
        self.commits.get(sha)
    }

    pub fn commit_at(&self, row: usize) -> Option<&Arc<Commit>> {
        self.commit_shas.get(row).and_then(|sha| self.commit(sha))
    }

    pub fn row_of(&self, sha: &CommitSha) -> Option<usize> {
        self.rows.get(sha).copied()
    }

    pub fn is_local(&self, sha: &CommitSha) -> bool {
        self.local_commit_shas.contains(sha)
    }

    pub fn local_commit_shas(&self) -> &[CommitSha] {
        &self.local_commit_shas
    }

    pub const fn selection(&self) -> &CommitSelection {
        &self.selection
    }

    pub fn selected_rows(&self) -> Vec<usize> {
        self.selection
            .shas()
            .iter()
            .filter_map(|sha| self.row_of(sha))
            .collect()
    }

    pub fn selected_commits(&self) -> Vec<Arc<Commit>> {
        self.selection
            .shas()
            .iter()
            .filter_map(|sha| self.commit(sha).cloned())
            .collect()
    }

    pub fn reload_for(&self, tip: Option<&CommitSha>) -> HistoryReload {
        let is_unchanged = tip.is_some() && self.tip.as_ref() == tip;
        if is_unchanged && !self.commit_shas.is_empty() {
            HistoryReload::LocalCommitsOnly
        } else {
            HistoryReload::Commits
        }
    }

    pub fn last_commit_is_local(&self) -> bool {
        self.commit_shas
            .last()
            .is_some_and(|sha| self.local_commit_shas.contains(sha))
    }

    fn store(&mut self, commits: Vec<Commit>) -> Vec<CommitSha> {
        commits
            .into_iter()
            .map(|commit| {
                let sha = commit.sha.clone();
                self.commits.insert(sha.clone(), Arc::new(commit));
                sha
            })
            .collect()
    }

    fn rebuild_rows(&mut self) {
        self.rows = self
            .commit_shas
            .iter()
            .enumerate()
            .map(|(row, sha)| (sha.clone(), row))
            .collect();
    }

    pub fn replace_commits(
        &mut self,
        tip: Option<CommitSha>,
        commits: Vec<Commit>,
    ) -> SelectionChange {
        self.generation = HistoryGeneration(self.generation.0.wrapping_add(1));
        self.has_more = commits.len() >= COMMIT_BATCH_SIZE;
        self.has_loaded = true;
        self.tip = tip;
        self.commit_shas = self.store(commits);
        self.rebuild_rows();
        self.update_or_select_first_commit()
    }

    pub fn show_comparison(&mut self, commits: Vec<Commit>) -> SelectionChange {
        let change = self.replace_commits(None, commits);
        self.has_more = false;
        change
    }

    fn update_or_select_first_commit(&mut self) -> SelectionChange {
        let is_selected_listed = self
            .selection
            .shas()
            .first()
            .is_some_and(|sha| self.rows.contains_key(sha));
        if is_selected_listed {
            return SelectionChange::Unchanged;
        }
        let first = self.commit_shas.first().cloned();
        let had_selection = !self.selection.shas().is_empty();
        match first {
            Some(sha) => self.select_commits(vec![sha], true),
            None if had_selection => {
                self.selection = CommitSelection::default();
                SelectionChange::Changed
            }
            None => SelectionChange::Unchanged,
        }
    }

    pub fn set_local_commits(&mut self, commits: Vec<Commit>) {
        self.local_commit_shas = self.store(commits);
    }

    pub fn append_local_commits(&mut self, commits: Vec<Commit>) -> Vec<Commit> {
        let fresh: Vec<Commit> = commits
            .into_iter()
            .filter(|commit| !self.local_commit_shas.contains(&commit.sha))
            .collect();
        self.local_commit_shas
            .extend(fresh.iter().map(|commit| commit.sha.clone()));
        fresh
    }

    pub fn append_commits(&mut self, generation: HistoryGeneration, commits: Vec<Commit>) -> bool {
        if generation != self.generation {
            return false;
        }
        self.has_more = !commits.is_empty();
        for sha in self.store(commits) {
            if !self.rows.contains_key(&sha) {
                self.rows.insert(sha.clone(), self.commit_shas.len());
                self.commit_shas.push(sha);
            }
        }
        true
    }

    pub fn select_commits(&mut self, shas: Vec<CommitSha>, is_contiguous: bool) -> SelectionChange {
        if self.selection.shas() == shas.as_slice() {
            return SelectionChange::Unchanged;
        }
        let ordered = self.ordered_by_history(&shas);
        let shas_in_diff = selection::shas_in_diff(&ordered, is_contiguous, &self.commits);
        self.selection = CommitSelection::new(shas, shas_in_diff, is_contiguous);
        SelectionChange::Changed
    }

    pub fn ordered_by_history(&self, shas: &[CommitSha]) -> Vec<CommitSha> {
        let mut ordered = shas.to_vec();
        ordered.sort_by_key(|sha| std::cmp::Reverse(self.row_of(sha)));
        ordered
    }

    pub fn ordered_selection(&self) -> Vec<CommitSha> {
        self.ordered_by_history(self.selection.shas())
    }

    pub fn apply_changeset(
        &mut self,
        shas: &[CommitSha],
        changeset: ChangesetData,
    ) -> Option<CommittedFileChange> {
        if self.selection.shas() != shas {
            return None;
        }
        self.selection.apply_changeset(changeset)
    }

    pub fn select_file(&mut self, file: CommittedFileChange) -> bool {
        self.selection.select_file(file)
    }

    pub fn apply_diff(&mut self, shas: &[CommitSha], file_id: &str, diff: Diff) -> bool {
        if self.selection.shas() != shas {
            return false;
        }
        self.selection.apply_diff(file_id, diff)
    }
}

#[cfg(test)]
mod tests;
