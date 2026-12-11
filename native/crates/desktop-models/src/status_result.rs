use crate::{AheadBehind, CommitSha, RebaseInternalState, WorkingDirectoryStatus};

#[derive(Clone, Debug, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each flag reports an independent marker of the repository, and several can be set at once"
)]
pub struct StatusResult {
    pub current_branch: Option<String>,
    pub current_upstream_branch: Option<String>,
    pub current_tip: Option<CommitSha>,
    pub branch_ahead_behind: Option<AheadBehind>,
    pub is_merge_head_found: bool,
    pub is_squash_message_found: bool,
    pub rebase_internal_state: Option<RebaseInternalState>,
    pub is_cherry_pick_head_found: bool,
    pub working_directory: WorkingDirectoryStatus,
    pub has_conflicted_files: bool,
}
