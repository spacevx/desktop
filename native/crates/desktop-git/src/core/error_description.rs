use super::error_kind::{GitErrorKind, parse_bad_config_value};

const AUTHENTICATION_FAILED: &str = "Authentication failed. Some common reasons include:
- You are not logged in to your account: see File > Options.
- You may need to log out and log back in to refresh your token.
- You do not have permission to access this repository.
- The repository is archived on GitHub. Check the repository settings to confirm you are still permitted to push commits.
- If you use SSH authentication, check that your key is added to the ssh-agent and associated with your account.
- If you use SSH authentication, ensure the host key verification passes for your repository hosting service.
- If you used username / password authentication, you might need to use a Personal Access Token instead of your account password. Check the documentation of your repository hosting service.";

const REPOSITORY_NOT_FOUND: &str = "The repository does not seem to exist anymore. You may not have access, or it may have been deleted or renamed.";

pub fn description_for_error(kind: GitErrorKind, stderr: &str) -> Option<String> {
    if kind == GitErrorKind::BadConfigValue {
        return Some(bad_config_description(stderr));
    }
    fixed_description(kind).map(str::to_owned)
}

fn bad_config_description(stderr: &str) -> String {
    parse_bad_config_value(stderr).map_or_else(
        || "Unsupported git configuration value.".to_owned(),
        |info| {
            format!(
                "Unsupported value '{}' for git config key '{}'",
                info.value, info.key
            )
        },
    )
}

#[expect(
    clippy::too_many_lines,
    reason = "one line of text for each kind of Git error"
)]
const fn fixed_description(kind: GitErrorKind) -> Option<&'static str> {
    use GitErrorKind as Kind;
    match kind {
        Kind::SshAuthenticationFailed
        | Kind::SshPermissionDenied
        | Kind::HttpsAuthenticationFailed => Some(AUTHENTICATION_FAILED),
        Kind::BadConfigValue => Some("Unsupported git configuration value."),
        Kind::SshKeyAuditUnverified => Some("The SSH key is unverified."),
        Kind::RemoteDisconnection => {
            Some("The remote disconnected. Check your Internet connection and try again.")
        }
        Kind::HostDown => Some("The host is down. Check your Internet connection and try again."),
        Kind::RebaseConflicts => Some(
            "We found some conflicts while trying to rebase. Please resolve the conflicts before continuing.",
        ),
        Kind::MergeConflicts => Some(
            "We found some conflicts while trying to merge. Please resolve the conflicts and commit the changes.",
        ),
        Kind::HttpsRepositoryNotFound | Kind::SshRepositoryNotFound => Some(REPOSITORY_NOT_FOUND),
        Kind::PushNotFastForward => Some(
            "The repository has been updated since you last pulled. Try pulling before pushing.",
        ),
        Kind::BranchDeletionFailed => {
            Some("Could not delete the branch. It was probably already deleted.")
        }
        Kind::DefaultBranchDeletionFailed => {
            Some("The branch is the repository's default branch and cannot be deleted.")
        }
        Kind::RevertConflicts => Some("To finish reverting, please merge and commit the changes."),
        Kind::EmptyRebasePatch => Some("There aren’t any changes left to apply."),
        Kind::NoMatchingRemoteBranch => {
            Some("There aren’t any remote branches that match the current branch.")
        }
        Kind::NothingToCommit => Some("There are no changes to commit."),
        Kind::NoSubmoduleMapping => Some(
            "A submodule was removed from .gitmodules, but the folder still exists in the repository. Delete the folder, commit the change, then try again.",
        ),
        Kind::SubmoduleRepositoryDoesNotExist => {
            Some("A submodule points to a location which does not exist.")
        }
        Kind::InvalidSubmoduleSha => Some("A submodule points to a commit which does not exist."),
        Kind::LocalPermissionDenied => Some("Permission denied."),
        Kind::InvalidMerge => Some("This is not something we can merge."),
        Kind::InvalidRebase => Some("This is not something we can rebase."),
        Kind::NonFastForwardMergeIntoEmptyHead => Some(
            "The merge you attempted is not a fast-forward, so it cannot be performed on an empty branch.",
        ),
        Kind::PatchDoesNotApply => {
            Some("The requested changes conflict with one or more files in the repository.")
        }
        Kind::BranchAlreadyExists => Some("A branch with that name already exists."),
        Kind::BadRevision => Some("Bad revision."),
        Kind::NotAGitRepository => Some("This is not a git repository."),
        Kind::ProtectedBranchForcePush => {
            Some("This branch is protected from force-push operations.")
        }
        Kind::ProtectedBranchRequiresReview => Some(
            "This branch is protected and any changes requires an approved review. Open a pull request with changes targeting this branch instead.",
        ),
        Kind::PushWithFileSizeExceedingLimit => Some(
            "The push operation includes a file which exceeds GitHub's file size restriction of 100MB. Please remove the file from history and try again.",
        ),
        Kind::HexBranchNameRejected => Some(
            "The branch name cannot be a 40-character string of hexadecimal characters, as this is the format that Git uses for representing objects.",
        ),
        Kind::ForcePushRejected => Some("The force push has been rejected for the current branch."),
        Kind::InvalidRefLength => Some("A ref cannot be longer than 255 characters."),
        Kind::CannotMergeUnrelatedHistories => {
            Some("Unable to merge unrelated histories in this repository.")
        }
        Kind::PushWithPrivateEmail => Some(
            "Cannot push these commits as they contain an email address marked as private on GitHub. To push anyway, visit https://github.com/settings/emails, uncheck \"Keep my email address private\", then switch back to GitHub Desktop to push your commits. You can then enable the setting again.",
        ),
        Kind::LfsAttributeDoesNotMatch => Some(
            "Git LFS attribute found in global Git configuration does not match expected value.",
        ),
        Kind::ProtectedBranchDeleteRejected => Some(
            "This branch cannot be deleted from the remote repository because it is marked as protected.",
        ),
        Kind::ProtectedBranchRequiredStatus => Some(
            "The push was rejected by the remote server because a required status check has not been satisfied.",
        ),
        Kind::BranchRenameFailed => Some("The branch could not be renamed."),
        Kind::PathDoesNotExist => Some("The path does not exist on disk."),
        Kind::InvalidObjectName => Some("The object was not found in the Git repository."),
        Kind::OutsideRepository => Some("This path is not a valid path inside the repository."),
        Kind::LockFileAlreadyExists => Some(
            "A lock file already exists in the repository, which blocks this operation from completing.",
        ),
        Kind::NoMergeToAbort => {
            Some("There is no merge in progress, so there is nothing to abort.")
        }
        Kind::NoExistingRemoteBranch => Some("The remote branch does not exist."),
        Kind::LocalChangesOverwritten => Some(
            "Unable to switch branches as there are working directory changes which would be overwritten. Please commit or stash your changes.",
        ),
        Kind::UnresolvedConflicts => {
            Some("There are unresolved conflicts in the working directory.")
        }
        Kind::TagAlreadyExists => Some("A tag with that name already exists"),
        Kind::ConfigLockFileAlreadyExists
        | Kind::RemoteAlreadyExists
        | Kind::MergeWithLocalChanges
        | Kind::RebaseWithLocalChanges
        | Kind::GpgFailedToSignData
        | Kind::ConflictModifyDeletedInBranch
        | Kind::MergeCommitNoMainlineOption
        | Kind::UnsafeDirectory
        | Kind::PathExistsButNotInRef
        | Kind::PushWithSecretDetected => None,
    }
}

#[cfg(test)]
mod tests {
    use super::description_for_error;
    use crate::GitErrorKind;

    #[test]
    fn describes_a_bad_config_value_with_its_key() {
        let stderr = "fatal: bad boolean config value 'maybe' for 'core.bare'";
        assert_eq!(
            description_for_error(GitErrorKind::BadConfigValue, stderr).unwrap(),
            "Unsupported value 'maybe' for git config key 'core.bare'"
        );
    }

    #[test]
    fn has_no_description_for_errors_the_application_handles_itself() {
        assert_eq!(
            description_for_error(GitErrorKind::RemoteAlreadyExists, ""),
            None
        );
        assert!(
            description_for_error(GitErrorKind::SshPermissionDenied, "")
                .unwrap()
                .starts_with("Authentication failed.")
        );
    }
}
