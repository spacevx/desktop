use std::path::PathBuf;

use desktop_git::parse_repository_identifier;
use desktop_models::{CommitSha, SubmoduleDiff, SubmoduleStatus};

const GITHUB_HOSTNAME: &str = "github.com";
const MISSING_HOSTNAME: &str = "null";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SubmoduleAccess {
    ReadOnly,
    Committable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SubmoduleItemIcon {
    Info,
    Modified,
    Added,
    Removed,
    Untracked,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShaRole {
    Only,
    Previous,
    New,
}

impl ShaRole {
    pub const fn copy_label(self) -> &'static str {
        match self {
            Self::Only => "Copy the full SHA",
            Self::Previous => "Copy the full previous SHA",
            Self::New => "Copy the full new SHA",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SubmoduleSpan {
    Text(String),
    Link { label: String, uri: String },
    Sha { sha: CommitSha, role: ShaRole },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubmoduleItem {
    pub icon: SubmoduleItemIcon,
    pub spans: Vec<SubmoduleSpan>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubmoduleDiffModel {
    pub items: Vec<SubmoduleItem>,
    pub repository_path: Option<PathBuf>,
}

fn text(value: impl Into<String>) -> SubmoduleSpan {
    SubmoduleSpan::Text(value.into())
}

const fn sha(sha: CommitSha, role: ShaRole) -> SubmoduleSpan {
    SubmoduleSpan::Sha { sha, role }
}

fn info_item(url: Option<&str>) -> Option<SubmoduleItem> {
    let identifier = parse_repository_identifier(url?)?;
    let hostname = identifier.hostname.as_deref().unwrap_or(MISSING_HOSTNAME);
    let suffix = if hostname == GITHUB_HOSTNAME {
        String::new()
    } else {
        format!(" ({hostname})")
    };
    let (owner, name) = (&identifier.owner, &identifier.name);
    Some(SubmoduleItem {
        icon: SubmoduleItemIcon::Info,
        spans: vec![
            text("This is a submodule based on the repository "),
            SubmoduleSpan::Link {
                label: format!("{owner}/{name}{suffix}"),
                uri: format!("https://{hostname}/{owner}/{name}"),
            },
            text("."),
        ],
    })
}

fn commit_item(diff: &SubmoduleDiff, access: SubmoduleAccess) -> Option<SubmoduleItem> {
    let (verb, suffix) = match access {
        SubmoduleAccess::ReadOnly => ("was", ""),
        SubmoduleAccess::Committable => (
            "has been",
            " This change can be committed to the parent repository.",
        ),
    };
    let ending = text(format!(".{suffix}"));
    let (icon, spans) = match (diff.old_sha.clone(), diff.new_sha.clone()) {
        (Some(old), Some(new)) => (
            SubmoduleItemIcon::Modified,
            vec![
                text("This submodule changed its commit from "),
                sha(old, ShaRole::Previous),
                text(" to "),
                sha(new, ShaRole::New),
                ending,
            ],
        ),
        (None, Some(new)) => (
            SubmoduleItemIcon::Added,
            vec![
                text(format!("This submodule {verb} added pointing at commit ")),
                sha(new, ShaRole::Only),
                ending,
            ],
        ),
        (Some(old), None) => (
            SubmoduleItemIcon::Removed,
            vec![
                text(format!(
                    "This submodule {verb} removed while it was pointing at commit "
                )),
                sha(old, ShaRole::Only),
                ending,
            ],
        ),
        (None, None) => return None,
    };
    Some(SubmoduleItem { icon, spans })
}

fn changes_item(status: SubmoduleStatus) -> Option<SubmoduleItem> {
    let changes = match (status.has_untracked_changes, status.has_modified_changes) {
        (true, true) => "modified and untracked",
        (true, false) => "untracked",
        (false, true) => "modified",
        (false, false) => return None,
    };
    Some(SubmoduleItem {
        icon: SubmoduleItemIcon::Untracked,
        spans: vec![text(format!(
            "This submodule has {changes} changes. Those changes must be committed inside of the submodule before they can be part of the parent repository."
        ))],
    })
}

impl SubmoduleDiffModel {
    pub fn of(diff: &SubmoduleDiff, access: SubmoduleAccess) -> Self {
        let items = [
            info_item(diff.url.as_deref()),
            commit_item(diff, access),
            changes_item(diff.status),
        ]
        .into_iter()
        .flatten()
        .collect();
        Self {
            items,
            repository_path: diff.url.as_ref().map(|_| diff.full_path.clone()),
        }
    }
}

#[cfg(test)]
mod tests;
