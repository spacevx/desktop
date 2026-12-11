use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

use desktop_git::ChangesetData;
use desktop_models::{Commit, CommitSha, CommittedFileChange, Diff};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CommitSelection {
    shas: Vec<CommitSha>,
    shas_in_diff: Vec<CommitSha>,
    is_contiguous: bool,
    changeset: ChangesetData,
    file: Option<CommittedFileChange>,
    diff: Option<Arc<Diff>>,
}

impl CommitSelection {
    pub(super) const fn new(
        shas: Vec<CommitSha>,
        shas_in_diff: Vec<CommitSha>,
        is_contiguous: bool,
    ) -> Self {
        Self {
            shas,
            shas_in_diff,
            is_contiguous,
            changeset: ChangesetData {
                files: Vec::new(),
                lines_added: 0,
                lines_deleted: 0,
            },
            file: None,
            diff: None,
        }
    }

    pub fn shas(&self) -> &[CommitSha] {
        &self.shas
    }

    pub fn shas_in_diff(&self) -> &[CommitSha] {
        &self.shas_in_diff
    }

    pub const fn is_contiguous(&self) -> bool {
        self.is_contiguous
    }

    pub const fn changeset(&self) -> &ChangesetData {
        &self.changeset
    }

    pub const fn file(&self) -> Option<&CommittedFileChange> {
        self.file.as_ref()
    }

    pub const fn diff(&self) -> Option<&Arc<Diff>> {
        self.diff.as_ref()
    }

    pub fn can_show_diff(&self) -> bool {
        !self.shas.is_empty() && (self.shas.len() == 1 || self.is_contiguous)
    }

    pub fn unreachable_count(&self) -> usize {
        if self.shas.len() <= 1 {
            return 0;
        }
        let in_diff: HashSet<&CommitSha> = self.shas_in_diff.iter().collect();
        self.shas
            .iter()
            .filter(|sha| !in_diff.contains(sha))
            .count()
    }

    pub(super) fn apply_changeset(
        &mut self,
        changeset: ChangesetData,
    ) -> Option<CommittedFileChange> {
        let file = self
            .file
            .clone()
            .or_else(|| changeset.files.first().cloned());
        self.changeset = changeset;
        self.file.clone_from(&file);
        self.diff = None;
        file
    }

    pub(super) fn select_file(&mut self, file: CommittedFileChange) -> bool {
        if self.shas.is_empty() {
            return false;
        }
        self.file = Some(file);
        self.diff = None;
        true
    }

    pub(super) fn apply_diff(&mut self, file_id: &str, diff: Diff) -> bool {
        let is_current = self.file.as_ref().is_some_and(|file| file.id() == file_id);
        if is_current {
            self.diff = Some(Arc::new(diff));
        }
        is_current
    }
}

pub fn is_contiguous(rows: &[usize]) -> bool {
    let mut sorted = rows.to_vec();
    sorted.sort_unstable();
    sorted
        .windows(2)
        .all(|pair| matches!(pair, [lower, upper] if lower.checked_add(1) == Some(*upper)))
}

pub(super) fn shas_in_diff(
    ordered: &[CommitSha],
    is_contiguous: bool,
    commits: &HashMap<CommitSha, Arc<Commit>>,
) -> Vec<CommitSha> {
    let Some(newest) = ordered
        .last()
        .filter(|_| ordered.len() > 1 && is_contiguous)
    else {
        return ordered.to_vec();
    };
    let selected: HashSet<&CommitSha> = ordered.iter().collect();
    let mut in_diff: Vec<CommitSha> = Vec::new();
    let mut visited: HashSet<CommitSha> = HashSet::new();
    let mut pending = vec![newest.clone()];
    while let Some(sha) = pending.pop() {
        if !visited.insert(sha.clone()) {
            continue;
        }
        if let Some(commit) = commits.get(&sha) {
            pending.extend(
                commit
                    .parent_shas
                    .iter()
                    .filter(|parent| selected.contains(parent) && !visited.contains(*parent))
                    .cloned(),
            );
        }
        in_diff.push(sha);
    }
    in_diff
}
