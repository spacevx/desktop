use desktop_models::{Commit, CommitOneLine};

use crate::Tip;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WorkingDirectory {
    Clean,
    HasChanges,
}

impl WorkingDirectory {
    pub const fn of_file_count(count: usize) -> Self {
        if count == 0 {
            Self::Clean
        } else {
            Self::HasChanges
        }
    }

    pub const fn is_clean(self) -> bool {
        matches!(self, Self::Clean)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CommitLocation {
    Local,
    Pushed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CommitRequestDecision {
    Proceed,
    Confirm,
}

pub fn undo_decision(
    commit: &Commit,
    working_directory: WorkingDirectory,
    is_confirming_undo: bool,
) -> CommitRequestDecision {
    let has_changes = !working_directory.is_clean();
    if (is_confirming_undo && has_changes) || commit.is_merge_commit() {
        CommitRequestDecision::Confirm
    } else {
        CommitRequestDecision::Proceed
    }
}

pub const fn reset_decision(working_directory: WorkingDirectory) -> CommitRequestDecision {
    match working_directory {
        WorkingDirectory::Clean => CommitRequestDecision::Proceed,
        WorkingDirectory::HasChanges => CommitRequestDecision::Confirm,
    }
}

pub const fn checkout_commit_decision(is_confirming_checkout: bool) -> CommitRequestDecision {
    if is_confirming_checkout {
        CommitRequestDecision::Confirm
    } else {
        CommitRequestDecision::Proceed
    }
}

pub const fn amend_decision(
    location: CommitLocation,
    tip: &Tip,
    is_confirming_force_push: bool,
) -> CommitRequestDecision {
    let is_pushed = matches!(location, CommitLocation::Pushed);
    if is_confirming_force_push && is_pushed && matches!(tip, Tip::Valid(_)) {
        CommitRequestDecision::Confirm
    } else {
        CommitRequestDecision::Proceed
    }
}

pub fn is_checked_out(tip: &Tip, commit: &CommitOneLine) -> bool {
    match tip {
        Tip::Valid(branch) => branch.tip == commit.sha,
        Tip::Detached { sha } => *sha == commit.sha,
        Tip::Unknown | Tip::Unborn { .. } => false,
    }
}

pub fn one_line(commit: &Commit) -> CommitOneLine {
    CommitOneLine {
        sha: commit.sha.clone(),
        summary: commit.summary.clone(),
    }
}

#[cfg(test)]
mod tests;
