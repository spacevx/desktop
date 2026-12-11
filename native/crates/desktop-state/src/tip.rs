use desktop_models::{Branch, BranchKind, BranchName, CommitSha, StatusResult};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Tip {
    #[default]
    Unknown,
    Unborn {
        reference: String,
    },
    Detached {
        sha: CommitSha,
    },
    Valid(Branch),
}

fn valid_branch(name: &str, upstream: Option<&str>, tip: &CommitSha) -> Option<Branch> {
    Some(Branch {
        name: BranchName::new(name).ok()?,
        upstream: upstream.and_then(|upstream| BranchName::new(upstream).ok()),
        tip: tip.clone(),
        kind: BranchKind::Local,
        reference: format!("refs/heads/{name}"),
    })
}

impl Tip {
    pub fn from_status(status: &StatusResult) -> Self {
        let upstream = status.current_upstream_branch.as_deref();
        match (status.current_branch.as_deref(), &status.current_tip) {
            (Some(name), Some(tip)) => {
                valid_branch(name, upstream, tip).map_or(Self::Unknown, Self::Valid)
            }
            (None, Some(tip)) => Self::Detached { sha: tip.clone() },
            (Some(name), None) => Self::Unborn {
                reference: name.to_owned(),
            },
            (None, None) => Self::Unknown,
        }
    }

    pub const fn branch(&self) -> Option<&Branch> {
        match self {
            Self::Valid(branch) => Some(branch),
            Self::Unknown | Self::Unborn { .. } | Self::Detached { .. } => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use desktop_models::{CommitSha, StatusResult, WorkingDirectoryStatus};

    use super::Tip;

    const SHA: &str = "0123456789abcdef0123456789abcdef01234567";

    fn status(branch: Option<&str>, tip: Option<&str>) -> StatusResult {
        StatusResult {
            current_branch: branch.map(str::to_owned),
            current_upstream_branch: Some("origin/main".to_owned()),
            current_tip: tip.map(|tip| CommitSha::new(tip).unwrap()),
            branch_ahead_behind: None,
            is_merge_head_found: false,
            is_squash_message_found: false,
            rebase_internal_state: None,
            is_cherry_pick_head_found: false,
            working_directory: WorkingDirectoryStatus::from_files(Vec::new()),
            has_conflicted_files: false,
        }
    }

    #[test]
    fn reads_a_branch_with_a_commit_as_valid() {
        let tip = Tip::from_status(&status(Some("main"), Some(SHA)));
        let branch = tip.branch().unwrap();
        assert_eq!(branch.name.as_str(), "main");
        assert_eq!(branch.reference, "refs/heads/main");
        assert_eq!(branch.upstream.as_ref().unwrap().as_str(), "origin/main");
        assert_eq!(branch.tip.as_str(), SHA);
    }

    #[test]
    fn reads_a_commit_without_a_branch_as_detached() {
        let tip = Tip::from_status(&status(None, Some(SHA)));
        assert_eq!(
            tip,
            Tip::Detached {
                sha: CommitSha::new(SHA).unwrap()
            }
        );
    }

    #[test]
    fn reads_a_branch_without_a_commit_as_unborn() {
        let tip = Tip::from_status(&status(Some("main"), None));
        assert_eq!(
            tip,
            Tip::Unborn {
                reference: "main".to_owned()
            }
        );
    }

    #[test]
    fn reads_an_empty_status_as_unknown() {
        assert_eq!(Tip::from_status(&status(None, None)), Tip::Unknown);
    }
}
