mod branch;
mod clone_options;
mod commit;
mod commit_identity;
mod diff;
mod diff_selection;
mod error;
mod file_change;
mod github_repository;
mod identifiers;
mod manual_conflict_resolution;
mod progress;
mod rebase;
mod remote;
mod repository;
mod status;
mod status_result;
mod worktree;

pub use branch::{
    AheadBehind, Branch, BranchKind, CompareResult, StartPoint, TrackingBranch,
    without_remote_prefix,
};
pub use clone_options::CloneOptions;
pub use commit::{Commit, CommitContext, CommitData, CommitOneLine, Trailer};
pub use commit_identity::{CommitIdentity, GitAuthor};
pub use diff::{
    DEFAULT_DIFF_EXPANSION_STEP, Diff, DiffHunk, DiffHunkExpansionType, DiffHunkHeader, DiffLine,
    DiffLineType, DiffType, Image, ImageDiff, ImageDiffType, LineEnding, LineEndingsChange,
    MAXIMUM_DIFF_STRING_SIZE, RawDiff, SubmoduleDiff, TextDiff, hunk_header_expansion_type,
    largest_line_number, parse_line_ending_text,
};
pub use diff_selection::{DiffSelection, DiffSelectionType, InitialSelection};
pub use error::ModelError;
pub use file_change::{
    CommittedFileChange, IncludeAllState, WorkingDirectoryFileChange, WorkingDirectoryStatus,
};
pub use github_repository::{AccountKind, GitHubRepository, Owner, RepositoryPermission};
pub use identifiers::{BranchName, CommitSha, RemoteName, RepositoryPath};
pub use manual_conflict_resolution::ManualConflictResolution;
pub use progress::{
    CheckoutProgress, CloneProgress, FetchProgress, MultiCommitOperationProgress, Progress,
    ProgressStep, PullProgress, PushProgress, RevertProgress,
};
pub use rebase::RebaseInternalState;
pub use remote::{FORKED_REMOTE_PREFIX, Remote, fork_pull_request_remote_name};
pub use repository::{
    AccountIdentity, ForkContributionTarget, LocalRepositoryState, Repository, WorkflowPreferences,
};
pub use status::{
    AppFileStatus, AppFileStatusDetail, AppFileStatusKind, ConflictedFileStatus, FileEntry,
    GitStatusEntry, IndexState, OrdinaryChange, SubmoduleStatus, UnmergedEntry,
    UnmergedEntrySummary,
};
pub use status_result::StatusResult;
pub use worktree::{WorktreeEntry, WorktreeKind};
