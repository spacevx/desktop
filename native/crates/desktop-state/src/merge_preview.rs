use desktop_git::{
    Git, MergeMethod, MergeTreeResult, determine_mergeability, get_ahead_behind,
    rev_symmetric_difference,
};
use desktop_models::{Branch, Repository};

use crate::format_count;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MergePreview {
    Loading,
    Ready {
        result: MergeTreeResult,
        commit_count: u32,
    },
}

impl MergePreview {
    pub const fn can_start(self) -> bool {
        match self {
            Self::Ready {
                result: MergeTreeResult::Conflicts { .. },
                ..
            } => true,
            Self::Ready {
                result: MergeTreeResult::Clean,
                commit_count,
            } => commit_count > 0,
            Self::Loading
            | Self::Ready {
                result: MergeTreeResult::Invalid,
                ..
            } => false,
        }
    }
}

pub fn can_start_merge(
    selected: Option<&Branch>,
    current: &Branch,
    preview: Option<MergePreview>,
) -> bool {
    let Some(selected) = selected else {
        return false;
    };
    selected.name != current.name && preview.is_some_and(MergePreview::can_start)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviewStatus {
    Loading,
    Clean,
    Conflicts,
    Invalid,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MessagePart {
    Text(String),
    Strong(String),
}

pub(crate) fn text(value: &str) -> MessagePart {
    MessagePart::Text(value.to_owned())
}

pub(crate) fn strong(value: &str) -> MessagePart {
    MessagePart::Strong(value.to_owned())
}

const fn pluralized(count: u32, singular: &'static str, plural: &'static str) -> &'static str {
    if count == 1 { singular } else { plural }
}

fn count_of(count: usize) -> u32 {
    u32::try_from(count).unwrap_or(u32::MAX)
}

impl MergePreview {
    pub const fn status(self) -> PreviewStatus {
        match self {
            Self::Loading => PreviewStatus::Loading,
            Self::Ready { result, .. } => match result {
                MergeTreeResult::Clean => PreviewStatus::Clean,
                MergeTreeResult::Conflicts { .. } => PreviewStatus::Conflicts,
                MergeTreeResult::Invalid => PreviewStatus::Invalid,
            },
        }
    }

    pub fn message(self, branch: &str, current: &str) -> Vec<MessagePart> {
        match self {
            Self::Loading => vec![text("Checking for ability to merge automatically...")],
            Self::Ready {
                result: MergeTreeResult::Clean,
                commit_count: 0,
            } => vec![
                strong(current),
                text(" is already up to date with "),
                strong(branch),
            ],
            Self::Ready {
                result: MergeTreeResult::Clean,
                commit_count,
            } => vec![
                text("This will merge "),
                strong(&format!(
                    "{} {}",
                    format_count(commit_count),
                    pluralized(commit_count, "commit", "commits")
                )),
                text(" from "),
                strong(branch),
                text(" into "),
                strong(current),
            ],
            Self::Ready {
                result: MergeTreeResult::Invalid,
                ..
            } => vec![text(
                "Unable to merge unrelated histories in this repository",
            )],
            Self::Ready {
                result: MergeTreeResult::Conflicts { conflicted_files },
                ..
            } => {
                let count = count_of(conflicted_files);
                vec![
                    text("There will be "),
                    strong(&format!(
                        "{} conflicted {}",
                        format_count(count),
                        pluralized(count, "file", "files")
                    )),
                    text(" when merging "),
                    strong(branch),
                    text(" into "),
                    strong(current),
                ]
            }
        }
    }
}

pub(crate) const TITLE_BRANCH_LENGTH: usize = 40;
const ELLIPSIS: char = '\u{2026}';

pub(crate) fn truncated_with_ellipsis(value: &str, length: usize) -> String {
    if value.chars().count() <= length {
        return value.to_owned();
    }
    let mut truncated: String = value.chars().take(length).collect();
    truncated.push(ELLIPSIS);
    truncated
}

pub fn choose_branch_title(method: MergeMethod, current: &str) -> Vec<MessagePart> {
    let prefix = match method {
        MergeMethod::MergeCommit => "Merge into ",
        MergeMethod::Squash => "Squash and Merge into ",
    };
    vec![
        text(prefix),
        strong(&truncated_with_ellipsis(current, TITLE_BRANCH_LENGTH)),
    ]
}

pub async fn load_merge_preview(
    git: &Git,
    repository: &Repository,
    current: &Branch,
    branch: &Branch,
) -> MergePreview {
    let result = determine_mergeability(git, repository, &current.tip, &branch.tip)
        .await
        .unwrap_or_else(|error| {
            log::error!("Failed determining mergeability: {error}");
            MergeTreeResult::Clean
        });
    if result == MergeTreeResult::Invalid {
        return MergePreview::Ready {
            result,
            commit_count: 0,
        };
    }
    let range = rev_symmetric_difference("", branch.name.as_str());
    let commit_count = get_ahead_behind(git, repository, &range)
        .await
        .ok()
        .flatten()
        .map_or(0, |ahead_behind| ahead_behind.behind);
    MergePreview::Ready {
        result,
        commit_count,
    }
}

#[cfg(test)]
mod tests;
