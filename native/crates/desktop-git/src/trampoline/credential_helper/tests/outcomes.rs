use super::{
    ENDPOINT, Harness, alice, background, bob, context_at, foreground, identity, repository,
    request,
};
use crate::trampoline::{accounts::LeaseError, credential_helper::CredentialOutcome};

#[test]
fn reports_the_outcome_of_repository_credentials() {
    let assigned = Harness::new(&[alice(), bob()], &[repository(Some("bob"))]);
    assigned.get("github.com");
    assert_eq!(assigned.outcomes(), [CredentialOutcome::AssignedAccount]);

    let prompted = Harness::new(&[alice(), bob()], &[repository(None)]);
    prompted.prompt_answers(&[Some(identity("bob", ENDPOINT))]);
    prompted.get("github.com");
    assert_eq!(prompted.outcomes(), [CredentialOutcome::AfterPrompt]);

    let cancelled = Harness::new(&[alice()], &[repository(None)]);
    cancelled.prompt_answers(&[None]);
    cancelled.get("github.com");
    assert_eq!(cancelled.outcomes(), [CredentialOutcome::NotProvided]);

    let in_background = Harness::new(&[alice()], &[repository(Some("bob"))]);
    in_background.get_with(background(), &request("https", "github.com"));
    assert_eq!(
        in_background.outcomes(),
        [CredentialOutcome::UnavailableInBackground]
    );
}

#[test]
fn reports_git_rejecting_a_github_credential() {
    let harness = Harness::new(&[alice()], &[repository(Some("alice"))]);
    let token = harness.token(foreground());
    assert_eq!(
        harness.run(&token, "erase", &request("https", "github.com")),
        None
    );
    assert_eq!(harness.outcomes(), [CredentialOutcome::Rejected]);
}

#[test]
fn reports_a_failed_credential_lease_before_propagating_it() {
    let harness = Harness::new(&[alice()], &[repository(Some("alice"))]);
    *harness.accounts.lease_failure.lock().unwrap() =
        Some(LeaseError::Unavailable("network error".to_owned()));
    assert_eq!(harness.get("github.com"), None);
    assert_eq!(harness.outcomes(), [CredentialOutcome::NotProvided]);
}

#[test]
fn does_not_report_requests_unrelated_to_a_repository_account() {
    let harness = Harness::new(&[alice()], &[repository(Some("alice"))]);
    assert_eq!(
        harness.get_with(context_at("C:/elsewhere"), &request("https", "github.com")),
        None
    );
    assert_eq!(harness.outcomes(), Vec::<CredentialOutcome>::new());
}

#[test]
fn returns_nothing_when_the_account_must_sign_in_again() {
    let harness = Harness::new(&[alice()], &[repository(Some("alice"))]);
    *harness.accounts.lease_failure.lock().unwrap() = Some(LeaseError::RequiresSignIn);
    assert_eq!(harness.get("github.com"), None);
    assert_eq!(harness.outcomes(), [CredentialOutcome::NotProvided]);
}
