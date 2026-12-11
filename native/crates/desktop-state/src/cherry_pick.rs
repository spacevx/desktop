use std::time::Duration;

use desktop_models::{
    Branch, CommitOneLine, CommitSha, MultiCommitOperationProgress, ProgressStep,
};

use crate::{BannerDismissal, BranchCreation, MessagePart};

const SUCCESS_TIMEOUT: Duration = Duration::from_secs(15);
const UNDONE_TIMEOUT: Duration = Duration::from_secs(5);
const SAME_BRANCH_TOOLTIP: &str = "You are not able to cherry-pick from and to the same branch";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CherryPickTargetOrigin {
    #[default]
    Existing,
    Created,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CherryPickUndo {
    pub undo_sha: CommitSha,
    pub branch_name: String,
    pub target_origin: CherryPickTargetOrigin,
    pub source_branch: Option<Branch>,
    pub count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CherryPickBanner {
    Successful {
        target_branch_name: String,
        count: usize,
        undo: Option<Box<CherryPickUndo>>,
    },
    ConflictsFound {
        target_branch_name: String,
    },
    Undone {
        target_branch_name: String,
        count: usize,
    },
}

impl CherryPickBanner {
    pub const fn dismissal(&self) -> BannerDismissal {
        match self {
            Self::Successful { .. } => BannerDismissal::Dismissable {
                timeout: Some(SUCCESS_TIMEOUT),
            },
            Self::Undone { .. } => BannerDismissal::Dismissable {
                timeout: Some(UNDONE_TIMEOUT),
            },
            Self::ConflictsFound { .. } => BannerDismissal::OnlyByAction,
        }
    }

    pub const fn element_id(&self) -> &'static str {
        match self {
            Self::Successful { .. } | Self::Undone { .. } => "successful",
            Self::ConflictsFound { .. } => "cherry-pick-conflicts-banner",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CherryPickRequest {
    pub commits: Vec<CommitOneLine>,
    pub source_branch: Option<Branch>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CherryPickRetry {
    OntoBranch {
        target_branch: Branch,
        request: CherryPickRequest,
    },
    CreateBranch {
        creation: BranchCreation,
        request: CherryPickRequest,
    },
}

pub const fn commits_noun(count: usize) -> &'static str {
    if count == 1 { "commit" } else { "commits" }
}

pub fn target_branch_dialog_title(count: usize) -> String {
    format!("Cherry-pick {count} {} to a branch", commits_noun(count))
}

pub fn cherry_pick_button_text(count: usize, selected: Option<&str>) -> Vec<MessagePart> {
    let noun = if count > 1 { "commits" } else { "commit" };
    let text = format!("Cherry-pick {count} {noun}");
    match selected {
        Some(branch) => vec![
            MessagePart::Text(format!("{text} to ")),
            MessagePart::Strong(branch.to_owned()),
            MessagePart::Text("…".to_owned()),
        ],
        None => vec![MessagePart::Text(text)],
    }
}

pub const fn create_branch_button_text() -> &'static str {
    "Cherry-pick to new branch"
}

pub fn same_branch_tooltip(selected: Option<&Branch>, current: &Branch) -> Option<&'static str> {
    selected
        .is_some_and(|selected| selected.name == current.name)
        .then_some(SAME_BRANCH_TOOLTIP)
}

pub fn can_cherry_pick_onto(
    selected: Option<&Branch>,
    current: &Branch,
    is_create_branch_state: bool,
) -> bool {
    let is_other_branch = selected.is_some_and(|selected| selected.name != current.name);
    is_other_branch || is_create_branch_state
}

pub fn successful_cherry_pick_message(count: usize, target: &str) -> Vec<MessagePart> {
    vec![
        MessagePart::Text(format!(
            "Successfully copied {count} {} to ",
            commits_noun(count)
        )),
        MessagePart::Strong(target.to_owned()),
        MessagePart::Text(".".to_owned()),
    ]
}

pub fn cherry_pick_undone_message(count: usize, target: &str) -> Vec<MessagePart> {
    vec![
        MessagePart::Text(format!(
            "Cherry-pick undone. Successfully removed the {count} copied {} from ",
            commits_noun(count)
        )),
        MessagePart::Strong(target.to_owned()),
        MessagePart::Text(".".to_owned()),
    ]
}

pub fn cherry_pick_conflicts_message(target: &str) -> Vec<MessagePart> {
    vec![
        MessagePart::Text("Resolve conflicts to continue cherry-picking onto ".to_owned()),
        MessagePart::Strong(target.to_owned()),
        MessagePart::Text(".".to_owned()),
    ]
}

pub fn initial_cherry_pick_progress(commits: &[CommitOneLine]) -> MultiCommitOperationProgress {
    MultiCommitOperationProgress {
        step: ProgressStep::default(),
        current_commit_summary: commits
            .last()
            .map_or_else(String::new, |commit| commit.summary.clone()),
        position: 1,
        total_commit_count: commits.len(),
    }
}

pub fn progress_title(operation: &str) -> String {
    format!("{operation} in progress")
}

pub fn progress_position(progress: &MultiCommitOperationProgress) -> String {
    format!(
        "Commit {} of {}",
        progress.position, progress.total_commit_count
    )
}

#[cfg(test)]
mod tests;
