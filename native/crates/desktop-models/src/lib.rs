mod branch;
mod commit;
mod commit_identity;
mod error;
mod github_repository;
mod identifiers;
mod progress;
mod remote;
mod repository;

pub use branch::{
    AheadBehind, Branch, BranchKind, CompareResult, StartPoint, TrackingBranch,
    without_remote_prefix,
};
pub use commit::{Commit, CommitContext, CommitData, CommitOneLine, Trailer};
pub use commit_identity::{CommitIdentity, GitAuthor};
pub use error::ModelError;
pub use github_repository::{AccountKind, GitHubRepository, Owner, RepositoryPermission};
pub use identifiers::{BranchName, CommitSha, RemoteName, RepositoryPath};
pub use progress::{
    CheckoutProgress, CloneProgress, FetchProgress, MultiCommitOperationProgress, Progress,
    ProgressStep, PullProgress, PushProgress, RevertProgress,
};
pub use remote::{FORKED_REMOTE_PREFIX, Remote, fork_pull_request_remote_name};
pub use repository::{
    AccountIdentity, ForkContributionTarget, LocalRepositoryState, Repository, WorkflowPreferences,
};
