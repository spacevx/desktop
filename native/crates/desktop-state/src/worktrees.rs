mod branch_name;
mod operations;
mod popup;

use std::path::{Path, PathBuf};

use desktop_git::AddWorktreeOptions;
use desktop_models::{Branch, BranchKind, WorktreeEntry, WorktreeKind};

use crate::Foldout;

pub use self::{
    branch_name::sanitized_ref_name,
    operations::{
        WorktreeChange, add_worktree_and_switch, canonical_mutation_path, delete_worktree_folder,
        is_still_missing, main_and_current, move_worktree_folder, switch_worktree,
    },
    popup::{
        DeferredCheckout, DeleteWorktreeOptions, WorktreeFailure, WorktreePopup, WorktreePresence,
    },
};

const MAIN_GROUP_LABEL: &str = "Main worktree";
const LINKED_GROUP_LABEL: &str = "Linked worktrees";
const MISSING_SUFFIX: &str = " (missing)";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WorktreeDropdownVisibility {
    #[default]
    WhenSeveral,
    Always,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorktreeDropdown {
    Hidden,
    Shown,
}

pub fn worktree_dropdown(
    worktree_count: usize,
    foldout: Option<Foldout>,
    visibility: WorktreeDropdownVisibility,
) -> WorktreeDropdown {
    let is_open = foldout == Some(Foldout::Worktree);
    let is_always = visibility == WorktreeDropdownVisibility::Always;
    if is_always || worktree_count > 1 || is_open {
        WorktreeDropdown::Shown
    } else {
        WorktreeDropdown::Hidden
    }
}

pub fn current_worktree<'a>(
    worktrees: &'a [WorktreeEntry],
    path: &Path,
) -> Option<&'a WorktreeEntry> {
    worktrees.iter().find(|worktree| worktree.path == path)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorktreeGroupKind {
    Main,
    Linked,
}

impl WorktreeGroupKind {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Main => MAIN_GROUP_LABEL,
            Self::Linked => LINKED_GROUP_LABEL,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorktreeGroup {
    pub kind: WorktreeGroupKind,
    pub worktrees: Vec<WorktreeEntry>,
}

pub fn group_worktrees(worktrees: &[WorktreeEntry]) -> Vec<WorktreeGroup> {
    let main = worktrees.iter().find(|worktree| worktree.is_main());
    let linked: Vec<WorktreeEntry> = worktrees
        .iter()
        .filter(|worktree| worktree.kind == WorktreeKind::Linked)
        .cloned()
        .collect();
    let mut groups = Vec::new();
    if let Some(main) = main {
        groups.push(WorktreeGroup {
            kind: WorktreeGroupKind::Main,
            worktrees: vec![main.clone()],
        });
    }
    if !linked.is_empty() {
        groups.push(WorktreeGroup {
            kind: WorktreeGroupKind::Linked,
            worktrees: linked,
        });
    }
    groups
}

pub fn worktree_tooltip(worktree: &WorktreeEntry) -> String {
    let missing = if worktree.is_prunable {
        MISSING_SUFFIX
    } else {
        ""
    };
    let mut lines = vec![
        format!("Name: {}{missing}", worktree.display_name()),
        format!("Path: {}", worktree.path.display()),
    ];
    match worktree.branch_name() {
        Some(branch) => lines.push(format!("Branch: {branch}")),
        None if !worktree.head.is_empty() => lines.push(format!("Commit: {}", worktree.head)),
        None => {}
    }
    lines.join("\n")
}

pub fn effective_branch_name(branch_name: &str, worktree_name: &str) -> String {
    if branch_name.is_empty() {
        sanitized_ref_name(worktree_name)
    } else {
        branch_name.to_owned()
    }
}

pub fn existing_branch<'a>(name: &str, branches: &'a [Branch]) -> Option<&'a Branch> {
    if name.is_empty() {
        return None;
    }
    branches.iter().find(|branch| branch.name.as_str() == name)
}

pub fn add_worktree_options(name: &str, branches: &[Branch]) -> AddWorktreeOptions {
    match existing_branch(name, branches) {
        Some(branch) if branch.kind == BranchKind::Remote => AddWorktreeOptions {
            create_branch: Some(branch.name_without_remote().to_owned()),
            commitish: Some(branch.reference.clone()),
        },
        Some(branch) => AddWorktreeOptions {
            create_branch: None,
            commitish: Some(branch.name.as_str().to_owned()),
        },
        None => AddWorktreeOptions {
            create_branch: Some(name.to_owned()),
            commitish: None,
        },
    }
}

pub fn renamed_worktree_path(worktree_path: &Path, new_name: &str) -> PathBuf {
    worktree_path
        .parent()
        .map_or_else(|| PathBuf::from(new_name), |parent| parent.join(new_name))
}

pub fn can_rename_worktree(new_name: &str, worktree_path: &Path) -> bool {
    let current = worktree_path.file_name().map(|name| name.to_string_lossy());
    !new_name.is_empty() && current.as_deref() != Some(new_name)
}

#[cfg(test)]
mod tests;
