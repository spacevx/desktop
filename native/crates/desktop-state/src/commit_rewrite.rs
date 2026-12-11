mod placement;

use std::{sync::Arc, time::Duration};

use desktop_models::{Commit, CommitContext, CommitSha, GitAuthor, Trailer};

use crate::BannerDismissal;

pub use self::placement::{
    CommitDropTarget, DraggedCommits, InsertionSide, KeyboardInsertion, KeyboardMotion,
    ReorderDrop, auto_scroll_delta, insertion_row, reorder_drop, squash_drop,
};

const PARENT_SUFFIX: &str = "^";
const CO_AUTHORED_BY: &str = "Co-authored-by";
const PARAGRAPH_SEPARATOR: &str = "\n\n";
const SQUASH_COMMIT_LABEL: &str = "squash commit";
const REORDER_COMMIT_LABEL: &str = "reorder commit";
const SUCCESS_TIMEOUT: Duration = Duration::from_secs(15);
const UNDONE_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RewriteKind {
    Squash,
    Reorder,
}

impl RewriteKind {
    pub const fn their_branch_label(self) -> &'static str {
        match self {
            Self::Squash => SQUASH_COMMIT_LABEL,
            Self::Reorder => REORDER_COMMIT_LABEL,
        }
    }

    const fn past_tense(self) -> &'static str {
        match self {
            Self::Squash => "squashed",
            Self::Reorder => "reordered",
        }
    }

    const fn label(self) -> &'static str {
        match self {
            Self::Squash => "Squash",
            Self::Reorder => "Reorder",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ForcePushCheck {
    Ask,
    Skip,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SquashPlan {
    pub to_squash: Vec<Arc<Commit>>,
    pub squash_onto: Arc<Commit>,
    pub last_retained_commit_ref: Option<String>,
    pub commit_context: CommitContext,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReorderPlan {
    pub to_move: Vec<Arc<Commit>>,
    pub before_commit: Option<Arc<Commit>>,
    pub last_retained_commit_ref: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SquashMessageRequest {
    pub to_squash: Vec<Arc<Commit>>,
    pub squash_onto: Arc<Commit>,
    pub last_retained_commit_ref: Option<String>,
    pub summary: String,
    pub description: String,
    pub co_authors: Vec<GitAuthor>,
}

impl SquashMessageRequest {
    pub fn new(
        to_squash: &[Arc<Commit>],
        squash_onto: Arc<Commit>,
        last_retained_commit_ref: Option<String>,
    ) -> Self {
        let to_squash: Vec<Arc<Commit>> = to_squash
            .iter()
            .filter(|commit| commit.sha != squash_onto.sha)
            .cloned()
            .collect();
        let mut involved = to_squash.clone();
        involved.push(Arc::clone(&squash_onto));
        Self {
            summary: squash_onto.summary.clone(),
            description: squashed_commit_description(&to_squash, &squash_onto),
            co_authors: unique_co_authors(&involved),
            to_squash,
            squash_onto,
            last_retained_commit_ref,
        }
    }

    pub const fn commit_count(&self) -> usize {
        self.to_squash.len().saturating_add(1)
    }

    pub fn title(&self) -> String {
        format!("Squash {} Commits", self.commit_count())
    }

    pub fn button_text(&self) -> String {
        self.title()
    }

    pub fn can_submit(summary: &str) -> bool {
        !summary.trim().is_empty()
    }

    pub fn commit_context(&self, summary: &str, description: &str) -> CommitContext {
        CommitContext {
            summary: summary.to_owned(),
            description: (!description.is_empty()).then(|| description.to_owned()),
            is_amend: false,
            trailers: self
                .co_authors
                .iter()
                .map(|author| Trailer {
                    token: CO_AUTHORED_BY.to_owned(),
                    value: author.to_string(),
                })
                .collect(),
        }
    }

    pub fn plan(&self, context: CommitContext) -> SquashPlan {
        SquashPlan {
            to_squash: self.to_squash.clone(),
            squash_onto: Arc::clone(&self.squash_onto),
            last_retained_commit_ref: self.last_retained_commit_ref.clone(),
            commit_context: context,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UndoPoint {
    pub kind: RewriteKind,
    pub sha: CommitSha,
    pub branch_name: String,
    pub count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RewriteBanner {
    Successful(UndoPoint),
    Undone { kind: RewriteKind, count: usize },
}

const fn pluralized(count: usize) -> &'static str {
    if count == 1 { "commit" } else { "commits" }
}

impl RewriteBanner {
    pub fn message(&self) -> String {
        match self {
            Self::Successful(undo) => format!(
                "Successfully {} {} {}.",
                undo.kind.past_tense(),
                undo.count,
                pluralized(undo.count)
            ),
            Self::Undone { kind, count } => {
                format!("{} of {count} {} undone.", kind.label(), pluralized(*count))
            }
        }
    }

    pub const fn dismissal(&self) -> BannerDismissal {
        let timeout = match self {
            Self::Successful(_) => SUCCESS_TIMEOUT,
            Self::Undone { .. } => UNDONE_TIMEOUT,
        };
        BannerDismissal::Dismissable {
            timeout: Some(timeout),
        }
    }

    pub const fn undo(&self) -> Option<&UndoPoint> {
        match self {
            Self::Successful(undo) => Some(undo),
            Self::Undone { .. } => None,
        }
    }
}

pub fn squashed_commit_description(to_squash: &[Arc<Commit>], squash_onto: &Commit) -> String {
    let messages = to_squash.iter().map(|commit| {
        format!(
            "{}{PARAGRAPH_SEPARATOR}{}",
            commit.summary.trim(),
            commit.body_without_co_authors.trim()
        )
    });
    std::iter::once(squash_onto.body_without_co_authors.trim().to_owned())
        .chain(messages)
        .filter(|description| !description.trim().is_empty())
        .collect::<Vec<_>>()
        .join(PARAGRAPH_SEPARATOR)
}

pub fn unique_co_authors(commits: &[Arc<Commit>]) -> Vec<GitAuthor> {
    let mut authors: Vec<GitAuthor> = Vec::new();
    for author in commits.iter().flat_map(|commit| commit.co_authors.iter()) {
        let is_known = authors
            .iter()
            .any(|known| known.email == author.email && known.name == author.name);
        if !is_known {
            authors.push(author.clone());
        }
    }
    authors
}

pub fn last_retained_commit_ref(
    rows: &[usize],
    commit_shas: &[CommitSha],
    has_more: bool,
) -> Option<String> {
    let maximum = rows.iter().copied().max()?;
    let is_last = maximum.saturating_add(1) >= commit_shas.len();
    if is_last && !has_more {
        return None;
    }
    commit_shas
        .get(maximum)
        .map(|sha| format!("{sha}{PARENT_SUFFIX}"))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RewriteAvailability {
    pub is_operation_in_progress: bool,
    pub is_history_mode: bool,
}

impl RewriteAvailability {
    pub const fn can_squash(self) -> bool {
        self.is_history_mode && !self.is_operation_in_progress
    }

    pub const fn can_reorder(self) -> bool {
        self.is_history_mode && !self.is_operation_in_progress
    }
}

#[cfg(test)]
mod tests;
