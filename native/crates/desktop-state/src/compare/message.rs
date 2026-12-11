use desktop_git::{MergeMethod, MergeTreeResult};

use crate::{MergePreview, MessagePart};

const MENU_BRANCH_LENGTH: usize = 25;
const DEFAULT_BRANCH_LABEL: &str = "default branch";
const ELLIPSIS: char = '\u{2026}';

fn text(value: &str) -> MessagePart {
    MessagePart::Text(value.to_owned())
}

fn strong(value: &str) -> MessagePart {
    MessagePart::Strong(value.to_owned())
}

const fn pluralized(count: usize, singular: &'static str, plural: &'static str) -> &'static str {
    if count == 1 { singular } else { plural }
}

const fn operation_word(method: MergeMethod) -> &'static str {
    match method {
        MergeMethod::MergeCommit => "merge",
        MergeMethod::Squash => "squash",
    }
}

pub fn comparison_merge_message(
    status: MergePreview,
    method: MergeMethod,
    branch: &str,
    current: &str,
) -> Option<Vec<MessagePart>> {
    match status {
        MergePreview::Loading => Some(vec![text(&format!(
            "Checking for ability to {} automatically{ELLIPSIS}",
            operation_word(method)
        ))]),
        MergePreview::Ready {
            result: MergeTreeResult::Clean,
            commit_count,
        } => {
            let count = usize::try_from(commit_count).unwrap_or(usize::MAX);
            (count > 0).then(|| {
                vec![
                    text("This will merge "),
                    strong(&format!(
                        "{count} {}",
                        pluralized(count, "commit", "commits")
                    )),
                    text(" from "),
                    strong(branch),
                    text(" into "),
                    strong(current),
                ]
            })
        }
        MergePreview::Ready {
            result: MergeTreeResult::Invalid,
            ..
        } => Some(vec![text(
            "Unable to merge unrelated histories in this repository",
        )]),
        MergePreview::Ready {
            result: MergeTreeResult::Conflicts { conflicted_files },
            ..
        } => Some(vec![
            text("There will be "),
            strong(&format!(
                "{conflicted_files} conflicted {}",
                pluralized(conflicted_files, "file", "files")
            )),
            text(" when merging "),
            strong(branch),
            text(" into "),
            strong(current),
        ]),
    }
}

fn truncated(value: &str, length: usize) -> String {
    if value.chars().count() <= length {
        return value.to_owned();
    }
    let mut truncated: String = value.chars().take(length).collect();
    truncated.push(ELLIPSIS);
    truncated
}

pub fn update_from_label(default_branch: Option<&str>) -> String {
    let name = truncated(
        default_branch.unwrap_or(DEFAULT_BRANCH_LABEL),
        MENU_BRANCH_LENGTH,
    );
    format!("&Update from {name}")
}
