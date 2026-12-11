use desktop_models::{Branch, CommitSha};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TargetCommit {
    pub sha: CommitSha,
    pub summary: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RemoteBranchPresence {
    Exists,
    Missing,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BranchPopup {
    CreateBranch {
        initial_name: String,
        target: Option<TargetCommit>,
    },
    RenameBranch {
        branch: Branch,
    },
    DeleteBranch {
        branch: Branch,
        remote: RemoteBranchPresence,
    },
    DeleteRemoteBranch {
        branch: Branch,
    },
    CreateTag {
        target: CommitSha,
        initial_name: String,
    },
    DeleteTag {
        name: String,
    },
}

impl BranchPopup {
    pub const fn create_branch() -> Self {
        Self::CreateBranch {
            initial_name: String::new(),
            target: None,
        }
    }

    pub const fn create_branch_from_commit(target: TargetCommit) -> Self {
        Self::CreateBranch {
            initial_name: String::new(),
            target: Some(target),
        }
    }

    pub const fn create_tag(target: CommitSha) -> Self {
        Self::CreateTag {
            target,
            initial_name: String::new(),
        }
    }
}
