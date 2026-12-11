use std::path::PathBuf;

use desktop_git::{CommandFailure, GitError, GitErrorKind, GitOutput};
use desktop_models::{GitHubRepository, Owner, Repository, RepositoryPath};

use super::{credential_popup_for_error, remote_message};
use crate::credentials::popup::CredentialPopup;

const WORKFLOW_STDERR: &str = "To https://github.com/desktop/desktop.git\n ! [remote rejected] main -> main (refusing to allow an OAuth App to create or update workflow `.github/workflows/ci.yml` without `workflow` scope)\nerror: failed to push some refs to 'https://github.com/desktop/desktop.git'\n";
const SAML_STDERR: &str = "remote: The 'desktop' organization has enabled or enforced SAML SSO. To access\nremote: this repository, you must re-authorize the OAuth Application `GitHub Desktop`.\nfatal: unable to access 'https://github.com/desktop/desktop.git/': The requested URL returned error: 403\n";

fn failure(stderr: &str, kind: Option<GitErrorKind>) -> GitError {
    GitError::Command(Box::new(CommandFailure {
        output: GitOutput {
            stdout: Vec::new(),
            stderr: stderr.as_bytes().to_vec(),
            exit_code: 128,
            error: kind,
            error_description: None,
            path: PathBuf::from("C:/repo"),
        },
        arguments: vec!["push".to_owned()],
        message: stderr.to_owned(),
        is_raw_message: true,
    }))
}

fn repository(is_on_github: bool) -> Repository {
    let mut repository = Repository::new(RepositoryPath::new("C:/repo").unwrap(), 1);
    repository.github_repository = is_on_github.then(|| GitHubRepository {
        name: "desktop".to_owned(),
        owner: Owner {
            login: "desktop".to_owned(),
            endpoint: "https://api.github.com".to_owned(),
            id: 1,
            kind: None,
        },
        database_id: 1,
        is_private: None,
        html_url: None,
        clone_url: None,
        has_issues_enabled: None,
        is_archived: None,
        permission: None,
        parent: None,
    });
    repository
}

#[test]
fn keeps_only_the_remote_lines() {
    assert_eq!(
        remote_message(SAML_STDERR),
        "The 'desktop' organization has enabled or enforced SAML SSO. To access\nthis repository, you must re-authorize the OAuth Application `GitHub Desktop`."
    );
}

#[test]
fn recognizes_a_push_rejected_for_a_workflow_file() {
    let error = failure(WORKFLOW_STDERR, None);
    assert_eq!(
        credential_popup_for_error(&error, &repository(true)),
        Some(CredentialPopup::WorkflowPushRejected {
            rejected_path: ".github/workflows/ci.yml".to_owned(),
        })
    );
}

#[test]
fn recognizes_an_organization_that_requires_saml_reauthorization() {
    let error = failure(SAML_STDERR, Some(GitErrorKind::HttpsAuthenticationFailed));
    assert_eq!(
        credential_popup_for_error(&error, &repository(true)),
        Some(CredentialPopup::ReauthorizationRequired {
            organization: "desktop".to_owned(),
            endpoint: "https://api.github.com".to_owned(),
        })
    );
}

#[test]
fn ignores_saml_messages_that_are_not_authentication_failures() {
    let error = failure(SAML_STDERR, Some(GitErrorKind::PushNotFastForward));
    assert_eq!(credential_popup_for_error(&error, &repository(true)), None);
    let error = failure(SAML_STDERR, None);
    assert_eq!(credential_popup_for_error(&error, &repository(true)), None);
}

#[test]
fn ignores_repositories_that_are_not_on_github() {
    let error = failure(WORKFLOW_STDERR, None);
    assert_eq!(credential_popup_for_error(&error, &repository(false)), None);
    let error = failure(SAML_STDERR, Some(GitErrorKind::SshPermissionDenied));
    assert_eq!(credential_popup_for_error(&error, &repository(false)), None);
}
