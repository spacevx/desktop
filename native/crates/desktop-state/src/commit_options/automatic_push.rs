use desktop_models::CommitContext;

use super::CommitOptions;
use crate::{Tip, commit_branch_name};

const BRANCH_CHANGED: &str = "Commits were saved locally, but the branch changed before automatic push. Review the current branch and use Push.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AutomaticPushContext<'a> {
    pub options: CommitOptions,
    pub commit: &'a CommitContext,
    pub tip: &'a Tip,
    pub is_push_allowed: bool,
}

pub fn branch_to_push_after_commit(context: AutomaticPushContext<'_>) -> Option<String> {
    let is_requested = context.options.is_pushing_after_commit()
        && context.is_push_allowed
        && !context.commit.is_amend;
    if is_requested {
        commit_branch_name(context.tip).map(str::to_owned)
    } else {
        None
    }
}

pub fn verify_branch_to_push(tip: &Tip, expected: &str) -> Result<(), &'static str> {
    match tip {
        Tip::Valid(branch) if branch.name.as_str() == expected => Ok(()),
        Tip::Valid(_) | Tip::Unborn { .. } | Tip::Detached { .. } | Tip::Unknown => {
            Err(BRANCH_CHANGED)
        }
    }
}

#[cfg(test)]
mod tests;
