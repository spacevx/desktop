use desktop_git::MergeMethod;
use desktop_models::{Branch, WorkingDirectoryFileChange};

use crate::{CherryPickRetry, ReorderPlan, SquashMessageRequest, SquashPlan};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OperationPopup {
    MultiCommitOperation,
    LocalChangesOverwritten {
        retry: RetryAction,
        files: Vec<String>,
    },
    CommitConflictsWarning {
        files: Vec<WorkingDirectoryFileChange>,
    },
    ConfirmForcePush {
        upstream_branch: String,
    },
    SquashMessage(Box<SquashMessageRequest>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RetryAction {
    Merge {
        their_branch: Box<Branch>,
        method: MergeMethod,
    },
    CherryPick(Box<CherryPickRetry>),
    Rebase {
        base_branch: Box<Branch>,
        target_branch: Box<Branch>,
    },
    Squash(Box<SquashPlan>),
    Reorder(Box<ReorderPlan>),
}

impl RetryAction {
    pub const fn name(&self) -> &'static str {
        match self {
            Self::Merge { .. } => "merge",
            Self::CherryPick(_) => "cherry-pick",
            Self::Rebase { .. } => "rebase",
            Self::Squash(_) => "squash",
            Self::Reorder(_) => "reorder",
        }
    }
}

const FILES_LIST_MARKER: &str = "files would be overwritten";
const ERROR_PREFIX: &str = "error:";
const FILE_INDENT: char = '\t';

pub fn parse_files_to_be_overwritten(error_message: &str) -> Vec<String> {
    let mut lines = error_message.split('\n');
    let is_list_start = |line: &str| {
        line.starts_with(ERROR_PREFIX) && line.contains(FILES_LIST_MARKER) && line.ends_with(':')
    };
    if !lines.by_ref().any(is_list_start) {
        return Vec::new();
    }
    lines
        .take_while(|line| line.starts_with(FILE_INDENT))
        .map(|line| line.trim_start().to_owned())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::parse_files_to_be_overwritten;

    #[test]
    fn reads_the_files_git_refuses_to_overwrite() {
        let message = "Updating abc..def\nerror: Your local changes to the following files would be overwritten by merge:\n\tREADME.md\n\tsrc/main.rs\nPlease commit your changes or stash them before you merge.\nAborting\n";
        assert_eq!(
            parse_files_to_be_overwritten(message),
            ["README.md", "src/main.rs"]
        );
    }

    #[test]
    fn returns_nothing_without_a_files_list() {
        let none: Vec<String> = Vec::new();
        assert_eq!(
            parse_files_to_be_overwritten("fatal: not a git repository"),
            none
        );
        assert_eq!(
            parse_files_to_be_overwritten("error: some files would be overwritten\n\tREADME.md"),
            none
        );
    }
}
