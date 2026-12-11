use std::sync::LazyLock;

use desktop_git::{GitError, GitErrorKind};
use desktop_models::Repository;
use regex::Regex;

use super::popup::CredentialPopup;

const REMOTE_PREFIX: &str = "remote: ";
const AUTHENTICATION_FAILURES: [GitErrorKind; 3] = [
    GitErrorKind::SshAuthenticationFailed,
    GitErrorKind::SshPermissionDenied,
    GitErrorKind::HttpsAuthenticationFailed,
];

static REJECTED_WORKFLOW: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(
        r"(?m)^ ! \[remote rejected\] .*? -> .*? \(refusing to allow an OAuth App to create or update workflow `(.*?)` without `workflow` scope\)",
    )
    .ok()
});
static SAML_REAUTHORIZATION: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(
        r"(?s)'([^']+)' organization has enabled or enforced SAML SSO.*?you must re-authorize",
    )
    .ok()
});

pub fn remote_message(stderr: &str) -> String {
    stderr
        .lines()
        .filter_map(|line| line.strip_prefix(REMOTE_PREFIX))
        .collect::<Vec<_>>()
        .join("\n")
}

fn first_capture(pattern: &LazyLock<Option<Regex>>, text: &str) -> Option<String> {
    let captures = pattern.as_ref()?.captures(text)?;
    Some(captures.get(1)?.as_str().to_owned())
}

fn rejected_workflow(error: &GitError) -> Option<CredentialPopup> {
    let failure = error.failure()?;
    let stderr = failure.output.stderr_text();
    let rejected_path = first_capture(&REJECTED_WORKFLOW, &failure.message)
        .or_else(|| first_capture(&REJECTED_WORKFLOW, &stderr))?;
    Some(CredentialPopup::WorkflowPushRejected { rejected_path })
}

fn saml_reauthorization(error: &GitError, endpoint: &str) -> Option<CredentialPopup> {
    let kind = error.kind()?;
    if !AUTHENTICATION_FAILURES.contains(&kind) {
        return None;
    }
    let stderr = error.failure()?.output.stderr_text();
    let organization = first_capture(&SAML_REAUTHORIZATION, &remote_message(&stderr))?;
    Some(CredentialPopup::ReauthorizationRequired {
        organization,
        endpoint: endpoint.to_owned(),
    })
}

pub fn credential_popup_for_error(
    error: &GitError,
    repository: &Repository,
) -> Option<CredentialPopup> {
    let github_repository = repository.github_repository.as_ref()?;
    rejected_workflow(error).or_else(|| saml_reauthorization(error, github_repository.endpoint()))
}

#[cfg(test)]
mod tests;
