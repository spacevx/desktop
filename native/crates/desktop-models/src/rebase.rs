use crate::CommitSha;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct RebaseInternalState {
    pub target_branch: String,
    pub base_branch_tip: CommitSha,
    pub original_branch_tip: CommitSha,
}
