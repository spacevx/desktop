mod ahead_behind_cache;
mod loader;
mod message;

use desktop_models::{AheadBehind, Branch};

pub use self::{
    ahead_behind_cache::{AheadBehindCache, AheadBehindKey},
    loader::{load_branch_ahead_behind, load_comparison, load_comparison_merge_status},
    message::{comparison_merge_message, update_from_label},
};
use crate::MergePreview;

const NO_BRANCHES_PLACEHOLDER: &str = "No branches to compare";
const SELECT_BRANCH_PLACEHOLDER: &str = "Select branch to compare…";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ComparisonMode {
    #[default]
    Behind,
    Ahead,
}

impl ComparisonMode {
    pub const ALL: [Self; 2] = [Self::Behind, Self::Ahead];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Behind => "Behind",
            Self::Ahead => "Ahead",
        }
    }

    pub const fn count(self, ahead_behind: AheadBehind) -> u32 {
        match self {
            Self::Behind => ahead_behind.behind,
            Self::Ahead => ahead_behind.ahead,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BranchComparison {
    pub branch: Branch,
    pub mode: ComparisonMode,
    pub ahead_behind: AheadBehind,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum CompareForm {
    #[default]
    History,
    Branch(BranchComparison),
}

impl CompareForm {
    pub const fn comparison(&self) -> Option<&BranchComparison> {
        match self {
            Self::History => None,
            Self::Branch(comparison) => Some(comparison),
        }
    }

    pub const fn allows_history_edits(&self) -> bool {
        matches!(self, Self::History)
    }

    pub const fn can_revert_commits(&self) -> bool {
        match self {
            Self::History => true,
            Self::Branch(comparison) => matches!(comparison.mode, ComparisonMode::Ahead),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BranchListVisibility {
    #[default]
    Hidden,
    Shown,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CompareState {
    pub form: CompareForm,
    pub filter_text: String,
    pub branch_list: BranchListVisibility,
    pub merge_status: Option<MergePreview>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CompareBranches {
    pub default_branch: Option<Branch>,
    pub branches: Vec<Branch>,
    pub recent_branches: Vec<Branch>,
}

impl CompareBranches {
    pub fn new(current: Option<&Branch>, all: &[Branch], default_branch: Option<&Branch>) -> Self {
        let current_name = current.map(|branch| &branch.name);
        let branches = all
            .iter()
            .filter(|branch| {
                Some(&branch.name) != current_name && !branch.is_desktop_fork_remote_branch()
            })
            .cloned()
            .collect();
        let default_branch = default_branch
            .filter(|default| current_name.is_some_and(|current| *current != default.name))
            .cloned();
        Self {
            default_branch,
            branches,
            recent_branches: Vec::new(),
        }
    }

    #[must_use]
    pub fn with_recent(mut self, recent: &[Branch], current: Option<&Branch>) -> Self {
        self.recent_branches = crate::without_branch(recent, current);
        self
    }

    pub const fn is_empty(&self) -> bool {
        self.branches.is_empty()
    }
}

pub const fn compare_placeholder(
    branches: &CompareBranches,
    form: &CompareForm,
) -> Option<&'static str> {
    if branches.is_empty() {
        Some(NO_BRANCHES_PLACEHOLDER)
    } else {
        match form {
            CompareForm::History => Some(SELECT_BRANCH_PLACEHOLDER),
            CompareForm::Branch(_) => None,
        }
    }
}

#[cfg(test)]
mod tests;
