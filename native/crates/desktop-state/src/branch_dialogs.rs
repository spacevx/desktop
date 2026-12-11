use std::collections::BTreeMap;

use desktop_git::BranchTracking;
use desktop_models::{Branch, BranchKind, BranchName, CommitSha, StartPoint};

use crate::{StateError, TargetCommit, Tip};

pub const MAXIMUM_TAG_NAME_LENGTH: usize = 245;
const NO_DEFAULT_BRANCH: &str = "Could not determine the default branch.";
const ONLY_BRANCH: &str = "It's not possible to delete the only existing branch in a repository.";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BranchBase {
    TargetCommit {
        summary: String,
        short_sha: String,
    },
    Detached {
        short_sha: String,
    },
    Unborn,
    Current {
        name: String,
        is_default: bool,
    },
    Choice {
        default_name: String,
        current_name: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BranchCreation {
    pub name: BranchName,
    pub start_point: Option<String>,
    pub tracking: BranchTracking,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TagNameProblem {
    TooLong,
    AlreadyExists(String),
}

pub fn branch_base(
    tip: &Tip,
    default_branch: Option<&Branch>,
    target: Option<&TargetCommit>,
) -> Option<BranchBase> {
    if let Some(target) = target {
        return Some(BranchBase::TargetCommit {
            summary: target.summary.clone(),
            short_sha: target.sha.short().to_owned(),
        });
    }
    match tip {
        Tip::Unknown => None,
        Tip::Detached { sha } => Some(BranchBase::Detached {
            short_sha: sha.short().to_owned(),
        }),
        Tip::Unborn { .. } => Some(BranchBase::Unborn),
        Tip::Valid(current) => Some(match default_branch {
            Some(default) if default.name != current.name => BranchBase::Choice {
                default_name: default.name.as_str().to_owned(),
                current_name: current.name.as_str().to_owned(),
            },
            Some(_) | None => BranchBase::Current {
                name: current.name.as_str().to_owned(),
                is_default: default_branch.is_some(),
            },
        }),
    }
}

pub fn initial_start_point(tip: &Tip, default_branch: Option<&Branch>) -> StartPoint {
    match (tip, default_branch) {
        (Tip::Detached { .. }, _) | (Tip::Unknown | Tip::Unborn { .. }, None) => StartPoint::Head,
        (_, Some(_)) => StartPoint::DefaultBranch,
        (Tip::Valid(_), None) => StartPoint::CurrentBranch,
    }
}

pub fn branch_creation(
    name: &str,
    start: StartPoint,
    target: Option<&TargetCommit>,
    default_branch: Option<&Branch>,
) -> Result<BranchCreation, StateError> {
    let name = BranchName::new(name)?;
    let start_point = match (target, start) {
        (Some(target), _) => Some(target.sha.as_str().to_owned()),
        (None, StartPoint::DefaultBranch | StartPoint::UpstreamDefaultBranch) => {
            let default =
                default_branch.ok_or_else(|| StateError::Message(NO_DEFAULT_BRANCH.to_owned()))?;
            Some(default.name.as_str().to_owned())
        }
        (None, StartPoint::CurrentBranch | StartPoint::Head) => None,
    };
    Ok(BranchCreation {
        name,
        start_point,
        tracking: BranchTracking::Default,
    })
}

pub fn existing_branch_error(name: &str, branches: &[Branch]) -> Option<String> {
    branches
        .iter()
        .any(|branch| branch.name.as_str() == name)
        .then(|| format!("A branch named {name} already exists."))
}

pub fn exists_on_remote(name: &str, branches: &[Branch]) -> bool {
    branches
        .iter()
        .any(|branch| branch.kind == BranchKind::Remote && branch.name_without_remote() == name)
}

pub fn can_create_branch(name: &str, error: Option<&str>) -> bool {
    !name.trim().is_empty() && error.is_none()
}

pub fn branch_to_checkout_after_delete(
    branch: &Branch,
    tip: &Tip,
    default_branch: Option<&Branch>,
    recent_branches: &[Branch],
) -> Result<Option<Branch>, StateError> {
    if let Tip::Valid(current) = tip
        && current.name != branch.name
    {
        return Ok(None);
    }
    default_branch
        .or_else(|| {
            recent_branches
                .iter()
                .find(|recent| recent.name != branch.name)
        })
        .cloned()
        .map(Some)
        .ok_or_else(|| StateError::Message(ONLY_BRANCH.to_owned()))
}

pub fn tag_name_problem(
    name: &str,
    local_tags: Option<&BTreeMap<String, CommitSha>>,
) -> Option<TagNameProblem> {
    if name.encode_utf16().count() > MAXIMUM_TAG_NAME_LENGTH {
        return Some(TagNameProblem::TooLong);
    }
    local_tags
        .is_some_and(|tags| tags.contains_key(name))
        .then(|| TagNameProblem::AlreadyExists(name.to_owned()))
}

#[cfg(test)]
mod tests;
