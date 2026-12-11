use std::sync::LazyLock;

use regex::Regex;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GitErrorKind {
    BadConfigValue,
    SshKeyAuditUnverified,
    SshAuthenticationFailed,
    SshPermissionDenied,
    HttpsAuthenticationFailed,
    RemoteDisconnection,
    HostDown,
    RebaseConflicts,
    MergeConflicts,
    HttpsRepositoryNotFound,
    SshRepositoryNotFound,
    PushNotFastForward,
    BranchDeletionFailed,
    DefaultBranchDeletionFailed,
    RevertConflicts,
    EmptyRebasePatch,
    NoMatchingRemoteBranch,
    NoExistingRemoteBranch,
    NothingToCommit,
    NoSubmoduleMapping,
    SubmoduleRepositoryDoesNotExist,
    InvalidSubmoduleSha,
    LocalPermissionDenied,
    InvalidMerge,
    InvalidRebase,
    NonFastForwardMergeIntoEmptyHead,
    PatchDoesNotApply,
    BranchAlreadyExists,
    BadRevision,
    NotAGitRepository,
    CannotMergeUnrelatedHistories,
    LfsAttributeDoesNotMatch,
    BranchRenameFailed,
    PathDoesNotExist,
    InvalidObjectName,
    OutsideRepository,
    LockFileAlreadyExists,
    NoMergeToAbort,
    LocalChangesOverwritten,
    UnresolvedConflicts,
    GpgFailedToSignData,
    ConflictModifyDeletedInBranch,
    PushWithFileSizeExceedingLimit,
    HexBranchNameRejected,
    ForcePushRejected,
    InvalidRefLength,
    ProtectedBranchRequiresReview,
    ProtectedBranchForcePush,
    ProtectedBranchDeleteRejected,
    ProtectedBranchRequiredStatus,
    PushWithPrivateEmail,
    ConfigLockFileAlreadyExists,
    RemoteAlreadyExists,
    TagAlreadyExists,
    MergeWithLocalChanges,
    RebaseWithLocalChanges,
    MergeCommitNoMainlineOption,
    UnsafeDirectory,
    PathExistsButNotInRef,
    PushWithSecretDetected,
}

const BAD_CONFIG_VALUE: &str = "fatal: bad (?:numeric|boolean) config value '(.+)' for '(.+)'";

const PATTERNS: &[(&str, GitErrorKind)] = &[
    (BAD_CONFIG_VALUE, GitErrorKind::BadConfigValue),
    (
        "ERROR: ([\\s\\S]+?)\\n+\\[EPOLICYKEYAGE\\]\\n+fatal: Could not read from remote repository.",
        GitErrorKind::SshKeyAuditUnverified,
    ),
    (
        "fatal: Authentication failed for 'https?://",
        GitErrorKind::HttpsAuthenticationFailed,
    ),
    (
        "fatal: Authentication failed",
        GitErrorKind::SshAuthenticationFailed,
    ),
    (
        "fatal: Could not read from remote repository.",
        GitErrorKind::SshPermissionDenied,
    ),
    (
        "The requested URL returned error: 403",
        GitErrorKind::HttpsAuthenticationFailed,
    ),
    (
        "fatal: [Tt]he remote end hung up unexpectedly",
        GitErrorKind::RemoteDisconnection,
    ),
    (
        "fatal: unable to access '(.+)': Failed to connect to (.+): Host is down",
        GitErrorKind::HostDown,
    ),
    (
        "Cloning into '(.+)'...\nfatal: unable to access '(.+)': Could not resolve host: (.+)",
        GitErrorKind::HostDown,
    ),
    (
        "Resolve all conflicts manually, mark them as resolved with",
        GitErrorKind::RebaseConflicts,
    ),
    (
        "(Merge conflict|Automatic merge failed; fix conflicts and then commit the result)",
        GitErrorKind::MergeConflicts,
    ),
    (
        "fatal: repository '(.+)' not found",
        GitErrorKind::HttpsRepositoryNotFound,
    ),
    (
        "ERROR: Repository not found",
        GitErrorKind::SshRepositoryNotFound,
    ),
    (
        "\\((non-fast-forward|fetch first)\\)\nerror: failed to push some refs to '.*'",
        GitErrorKind::PushNotFastForward,
    ),
    (
        "error: unable to delete '(.+)': remote ref does not exist",
        GitErrorKind::BranchDeletionFailed,
    ),
    (
        "\\[remote rejected\\] (.+) \\(deletion of the current branch prohibited\\)",
        GitErrorKind::DefaultBranchDeletionFailed,
    ),
    (
        "error: could not revert .*\nhint: after resolving the conflicts, mark the corrected paths\nhint: with 'git add <paths>' or 'git rm <paths>'\nhint: and commit the result with 'git commit'",
        GitErrorKind::RevertConflicts,
    ),
    (
        "Applying: .*\nNo changes - did you forget to use 'git add'\\?\nIf there is nothing left to stage, chances are that something else\n.*",
        GitErrorKind::EmptyRebasePatch,
    ),
    (
        "There are no candidates for (rebasing|merging) among the refs that you just fetched.\nGenerally this means that you provided a wildcard refspec which had no\nmatches on the remote end.",
        GitErrorKind::NoMatchingRemoteBranch,
    ),
    (
        "Your configuration specifies to merge with the ref '(.+)'\nfrom the remote, but no such ref was fetched.",
        GitErrorKind::NoExistingRemoteBranch,
    ),
    ("nothing to commit", GitErrorKind::NothingToCommit),
    (
        "[Nn]o submodule mapping found in .gitmodules for path '(.+)'",
        GitErrorKind::NoSubmoduleMapping,
    ),
    (
        "fatal: repository '(.+)' does not exist\nfatal: clone of '.+' into submodule path '(.+)' failed",
        GitErrorKind::SubmoduleRepositoryDoesNotExist,
    ),
    (
        "Fetched in submodule path '(.+)', but it did not contain (.+). Direct fetching of that commit failed.",
        GitErrorKind::InvalidSubmoduleSha,
    ),
    (
        "fatal: could not create work tree dir '(.+)'.*: Permission denied",
        GitErrorKind::LocalPermissionDenied,
    ),
    (
        "merge: (.+) - not something we can merge",
        GitErrorKind::InvalidMerge,
    ),
    ("invalid upstream (.+)", GitErrorKind::InvalidRebase),
    (
        "fatal: Non-fast-forward commit does not make sense into an empty head",
        GitErrorKind::NonFastForwardMergeIntoEmptyHead,
    ),
    (
        "error: (.+): (patch does not apply|already exists in working directory)",
        GitErrorKind::PatchDoesNotApply,
    ),
    (
        "fatal: [Aa] branch named '(.+)' already exists.?",
        GitErrorKind::BranchAlreadyExists,
    ),
    ("fatal: bad revision '(.*)'", GitErrorKind::BadRevision),
    (
        "fatal: [Nn]ot a git repository \\(or any of the parent directories\\): (.*)",
        GitErrorKind::NotAGitRepository,
    ),
    (
        "fatal: refusing to merge unrelated histories",
        GitErrorKind::CannotMergeUnrelatedHistories,
    ),
    (
        "[Tt]he .+ attribute should be .+ but is .+",
        GitErrorKind::LfsAttributeDoesNotMatch,
    ),
    (
        "fatal: Branch rename failed",
        GitErrorKind::BranchRenameFailed,
    ),
    (
        "fatal: path '(.+)' does not exist .+",
        GitErrorKind::PathDoesNotExist,
    ),
    (
        "fatal: invalid object name '(.+)'.",
        GitErrorKind::InvalidObjectName,
    ),
    (
        "fatal: .+: '(.+)' is outside repository",
        GitErrorKind::OutsideRepository,
    ),
    (
        "Another git process seems to be running in this repository, e.g.",
        GitErrorKind::LockFileAlreadyExists,
    ),
    (
        "fatal: There is no merge to abort",
        GitErrorKind::NoMergeToAbort,
    ),
    (
        "error: (?:Your local changes to the following|The following untracked working tree) files would be overwritten by checkout:",
        GitErrorKind::LocalChangesOverwritten,
    ),
    (
        "You must edit all merge conflicts and then\nmark them as resolved using git add|fatal: Exiting because of an unresolved conflict",
        GitErrorKind::UnresolvedConflicts,
    ),
    (
        "error: gpg failed to sign the data",
        GitErrorKind::GpgFailedToSignData,
    ),
    (
        "CONFLICT \\(modify/delete\\): (.+) deleted in (.+) and modified in (.+)",
        GitErrorKind::ConflictModifyDeletedInBranch,
    ),
    (
        "error: GH001: ",
        GitErrorKind::PushWithFileSizeExceedingLimit,
    ),
    ("error: GH002: ", GitErrorKind::HexBranchNameRejected),
    (
        "error: GH003: Sorry, force-pushing to (.+) is not allowed.",
        GitErrorKind::ForcePushRejected,
    ),
    (
        "error: GH005: Sorry, refs longer than (.+) bytes are not allowed",
        GitErrorKind::InvalidRefLength,
    ),
    (
        "error: GH006: Protected branch update failed for (.+)\nremote: error: At least one approved review is required",
        GitErrorKind::ProtectedBranchRequiresReview,
    ),
    (
        "error: GH006: Protected branch update failed for (.+)\nremote: error: Cannot force-push to a protected branch",
        GitErrorKind::ProtectedBranchForcePush,
    ),
    (
        "error: GH006: Protected branch update failed for (.+)\nremote: error: Cannot delete a protected branch",
        GitErrorKind::ProtectedBranchDeleteRejected,
    ),
    (
        "error: GH006: Protected branch update failed for (.+).\nremote: error: Required status check \"(.+)\" is expected",
        GitErrorKind::ProtectedBranchRequiredStatus,
    ),
    (
        "error: GH007: Your push would publish a private email address.",
        GitErrorKind::PushWithPrivateEmail,
    ),
    (
        "error: could not lock config file (.+): File exists",
        GitErrorKind::ConfigLockFileAlreadyExists,
    ),
    (
        "error: remote (.+) already exists.",
        GitErrorKind::RemoteAlreadyExists,
    ),
    (
        "fatal: tag '(.+)' already exists",
        GitErrorKind::TagAlreadyExists,
    ),
    (
        "error: Your local changes to the following files would be overwritten by merge:\n",
        GitErrorKind::MergeWithLocalChanges,
    ),
    (
        "error: cannot (pull with rebase|rebase): You have unstaged changes\\.\n\\s*error: [Pp]lease commit or stash them\\.",
        GitErrorKind::RebaseWithLocalChanges,
    ),
    (
        "error: commit (.+) is a merge but no -m option was given",
        GitErrorKind::MergeCommitNoMainlineOption,
    ),
    (
        "fatal: detected dubious ownership in repository at (.+)",
        GitErrorKind::UnsafeDirectory,
    ),
    (
        "fatal: path '(.+)' exists on disk, but not in '(.+)'",
        GitErrorKind::PathExistsButNotInRef,
    ),
    (
        "GITHUB PUSH PROTECTION[.\\s\\S]+Push cannot contain secrets",
        GitErrorKind::PushWithSecretDetected,
    ),
];

static MATCHERS: LazyLock<Vec<(Regex, GitErrorKind)>> = LazyLock::new(|| {
    PATTERNS
        .iter()
        .filter_map(|(pattern, kind)| Regex::new(pattern).ok().map(|regex| (regex, *kind)))
        .collect()
});

static BAD_CONFIG_MATCHER: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(BAD_CONFIG_VALUE).ok());

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BadConfigValue {
    pub key: String,
    pub value: String,
}

impl GitErrorKind {
    pub fn parse(output: &str) -> Option<Self> {
        MATCHERS
            .iter()
            .find(|(regex, _)| regex.is_match(output))
            .map(|(_, kind)| *kind)
    }

    pub const fn is_authentication_failure(self) -> bool {
        matches!(
            self,
            Self::SshAuthenticationFailed
                | Self::SshPermissionDenied
                | Self::HttpsAuthenticationFailed
        )
    }
}

pub fn parse_bad_config_value(stderr: &str) -> Option<BadConfigValue> {
    let captures = BAD_CONFIG_MATCHER.as_ref()?.captures(stderr)?;
    Some(BadConfigValue {
        key: captures.get(2)?.as_str().to_owned(),
        value: captures.get(1)?.as_str().to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::{GitErrorKind, MATCHERS, PATTERNS, parse_bad_config_value};

    #[test]
    fn every_pattern_compiles() {
        assert_eq!(MATCHERS.len(), PATTERNS.len());
    }

    #[test]
    fn prefers_the_first_matching_pattern() {
        let https = "fatal: Authentication failed for 'https://github.com/desktop/desktop.git/'";
        assert_eq!(
            GitErrorKind::parse(https),
            Some(GitErrorKind::HttpsAuthenticationFailed)
        );
        assert_eq!(
            GitErrorKind::parse("fatal: Authentication failed"),
            Some(GitErrorKind::SshAuthenticationFailed)
        );
    }

    #[test]
    fn recognizes_multi_line_errors() {
        let output = "To github.com:desktop/desktop.git\n ! [rejected] main -> main (non-fast-forward)\nerror: failed to push some refs to 'github.com:desktop/desktop.git'";
        assert_eq!(
            GitErrorKind::parse(output),
            Some(GitErrorKind::PushNotFastForward)
        );
        assert_eq!(GitErrorKind::parse("Already up to date."), None);
    }

    #[test]
    fn reads_the_key_and_value_of_a_bad_config_value() {
        let info =
            parse_bad_config_value("fatal: bad numeric config value 'abc' for 'core.autocrlf'")
                .unwrap();
        assert_eq!(info.key, "core.autocrlf");
        assert_eq!(info.value, "abc");
    }
}
