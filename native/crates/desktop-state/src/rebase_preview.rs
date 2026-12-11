use desktop_git::{Git, get_commits_between_commits};
use desktop_models::{Branch, CommitOneLine, Repository};

use crate::{
    MessagePart, PreviewStatus,
    merge_preview::{TITLE_BRANCH_LENGTH, strong, text, truncated_with_ellipsis},
};

const REBASE_ONTO_ITSELF: &str = "You are not able to rebase this branch onto itself.";
const ALREADY_UP_TO_DATE: &str =
    "The current branch is already up to date with the selected branch.";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RebasePreview {
    Loading,
    Clean {
        commits_ahead: Vec<CommitOneLine>,
        commits_behind: Vec<CommitOneLine>,
    },
    Invalid,
}

const fn pluralized_commits(count: usize) -> &'static str {
    if count == 1 { "commit" } else { "commits" }
}

impl RebasePreview {
    pub const fn status(&self) -> PreviewStatus {
        match self {
            Self::Loading => PreviewStatus::Loading,
            Self::Clean { .. } => PreviewStatus::Clean,
            Self::Invalid => PreviewStatus::Invalid,
        }
    }

    const fn commits_behind_count(&self) -> Option<usize> {
        match self {
            Self::Clean { commits_behind, .. } => Some(commits_behind.len()),
            Self::Loading | Self::Invalid => None,
        }
    }

    pub fn message(&self, base: &str, current: &str) -> Vec<MessagePart> {
        match self {
            Self::Loading => vec![text("Checking for ability to rebase automatically\u{2026}")],
            Self::Invalid => vec![text(
                "Unable to start rebase. Check you have chosen a valid branch.",
            )],
            Self::Clean {
                commits_ahead,
                commits_behind,
            } => clean_message(commits_ahead.len(), commits_behind.len(), base, current),
        }
    }
}

fn clean_message(ahead: usize, behind: usize, base: &str, current: &str) -> Vec<MessagePart> {
    if behind > 0 && ahead == 0 {
        return vec![
            text("This will fast-forward "),
            strong(current),
            text(" by "),
            strong(&format!("{behind} {}", pluralized_commits(behind))),
            text(" to match "),
            strong(base),
        ];
    }
    if behind > 0 {
        return vec![
            text("This will update "),
            strong(current),
            text(" by applying its "),
            strong(&format!("{ahead} {}", pluralized_commits(ahead))),
            text(" on top of "),
            strong(base),
        ];
    }
    vec![
        strong(current),
        text(" is already up to date with "),
        strong(base),
    ]
}

pub fn can_start_rebase(
    selected: Option<&Branch>,
    current: &Branch,
    preview: Option<&RebasePreview>,
) -> bool {
    let Some(selected) = selected else {
        return false;
    };
    if selected.name == current.name {
        return false;
    }
    preview
        .and_then(RebasePreview::commits_behind_count)
        .is_some_and(|count| count > 0)
}

pub fn rebase_button_tooltip(
    selected: Option<&Branch>,
    current: &Branch,
    preview: Option<&RebasePreview>,
) -> Option<&'static str> {
    if selected.is_some_and(|selected| selected.name == current.name) {
        return Some(REBASE_ONTO_ITSELF);
    }
    let is_behind = preview
        .and_then(RebasePreview::commits_behind_count)
        .is_some_and(|count| count > 0);
    (!is_behind).then_some(ALREADY_UP_TO_DATE)
}

pub fn rebase_dialog_title(current: &str) -> Vec<MessagePart> {
    vec![
        text("Rebase "),
        strong(&truncated_with_ellipsis(current, TITLE_BRANCH_LENGTH)),
    ]
}

pub async fn load_rebase_preview(
    git: &Git,
    repository: &Repository,
    base: &Branch,
    target: &Branch,
) -> RebasePreview {
    let behind = get_commits_between_commits(git, repository, &target.tip, &base.tip).await;
    let ahead = get_commits_between_commits(git, repository, &base.tip, &target.tip).await;
    let commits_behind = match behind {
        Ok(Some(commits)) => commits,
        Ok(None) => return RebasePreview::Invalid,
        Err(error) => {
            log::error!("Failed computing the rebase preview: {error}");
            return RebasePreview::Invalid;
        }
    };
    RebasePreview::Clean {
        commits_ahead: ahead.ok().flatten().unwrap_or_default(),
        commits_behind,
    }
}

#[cfg(test)]
mod tests;
