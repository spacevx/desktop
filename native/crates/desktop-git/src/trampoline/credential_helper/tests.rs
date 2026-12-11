use std::{
    path::PathBuf,
    sync::{Arc, Mutex, atomic::Ordering},
};

use desktop_models::{AccountIdentity, GitHubRepository, Owner, Repository, RepositoryPath};

use super::{CredentialHelperHandler, CredentialHelperStores, CredentialOutcome};
use crate::{
    test_support::block_on,
    trampoline::{
        accounts::GitAccount,
        command::{TrampolineCommand, TrampolineCommandHandler, TrampolineCommandIdentifier},
        fakes::{FakeAccounts, FakeCredentials, FakePrompter},
        tokens::{TokenContext, TrampolineToken, TrampolineTokens},
    },
};

mod generic;
mod outcomes;

pub(super) const ENDPOINT: &str = "https://api.github.com";
const REPOSITORY_PATH: &str = "C:/repo";

pub(super) fn account(login: &str, endpoint: &str) -> GitAccount {
    GitAccount {
        login: login.to_owned(),
        endpoint: endpoint.to_owned(),
        token: format!("{login}-token"),
    }
}

pub(super) fn identity(login: &str, endpoint: &str) -> AccountIdentity {
    AccountIdentity {
        endpoint: endpoint.to_owned(),
        login: login.to_owned(),
    }
}

fn local_repository() -> Repository {
    Repository::new(RepositoryPath::new(REPOSITORY_PATH).unwrap(), 1)
}

pub(super) fn repository(login: Option<&str>) -> Repository {
    let mut repository = local_repository();
    repository.github_repository = Some(GitHubRepository {
        name: "repo".to_owned(),
        owner: Owner {
            login: "owner".to_owned(),
            endpoint: ENDPOINT.to_owned(),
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
    repository.login = login.map(str::to_owned);
    repository
}

pub(super) struct Harness {
    pub(super) tokens: TrampolineTokens,
    pub(super) accounts: Arc<FakeAccounts>,
    pub(super) credentials: Arc<FakeCredentials>,
    pub(super) prompter: Arc<FakePrompter>,
    pub(super) outcomes: Arc<Mutex<Vec<CredentialOutcome>>>,
    pub(super) handler: CredentialHelperHandler,
}

impl Harness {
    pub(super) fn new(accounts: &[GitAccount], repositories: &[Repository]) -> Self {
        let tokens = TrampolineTokens::new();
        let fake_accounts = Arc::new(FakeAccounts::default());
        *fake_accounts.accounts.lock().unwrap() = accounts.to_vec();
        *fake_accounts.repositories.lock().unwrap() = repositories.to_vec();
        let credentials = Arc::new(FakeCredentials::default());
        let prompter = Arc::new(FakePrompter::default());
        let outcomes = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&outcomes);
        let stores = CredentialHelperStores {
            accounts: Arc::<FakeAccounts>::clone(&fake_accounts),
            credentials: Arc::<FakeCredentials>::clone(&credentials),
            prompter: Arc::<FakePrompter>::clone(&prompter),
        };
        let handler = CredentialHelperHandler::new(tokens.clone(), stores)
            .with_outcome_listener(Arc::new(move |outcome| sink.lock().unwrap().push(outcome)));
        Self {
            tokens,
            accounts: fake_accounts,
            credentials,
            prompter,
            outcomes,
            handler,
        }
    }

    pub(super) fn token(&self, context: TokenContext) -> TrampolineToken {
        self.tokens.request(context)
    }

    pub(super) fn run(
        &self,
        token: &TrampolineToken,
        operation: &str,
        stdin: &str,
    ) -> Option<String> {
        let command = TrampolineCommand {
            identifier: TrampolineCommandIdentifier::CredentialHelper,
            token: token.as_str().to_owned(),
            parameters: vec![operation.to_owned()],
            environment_variables: std::collections::BTreeMap::new(),
            stdin: stdin.to_owned(),
        };
        block_on(self.handler.handle(&command))
    }

    pub(super) fn get_with(&self, context: TokenContext, stdin: &str) -> Option<String> {
        let token = self.token(context);
        self.run(&token, "get", stdin)
    }

    pub(super) fn get(&self, host: &str) -> Option<String> {
        self.get_with(foreground(), &request("https", host))
    }

    pub(super) fn prompt_answers(&self, answers: &[Option<AccountIdentity>]) {
        let mut queue = self.prompter.repository_accounts.lock().unwrap();
        queue.extend(answers.iter().cloned());
    }

    pub(super) fn outcomes(&self) -> Vec<CredentialOutcome> {
        self.outcomes.lock().unwrap().clone()
    }
}

pub(super) fn context_at(path: &str) -> TokenContext {
    TokenContext {
        path: PathBuf::from(path),
        is_background_task: false,
        fallback_account: None,
    }
}

pub(super) fn foreground() -> TokenContext {
    context_at(REPOSITORY_PATH)
}

pub(super) fn background() -> TokenContext {
    TokenContext {
        is_background_task: true,
        ..foreground()
    }
}

fn cloning(fallback: Option<AccountIdentity>) -> TokenContext {
    TokenContext {
        fallback_account: fallback,
        ..context_at("C:/cloning")
    }
}

pub(super) fn request(protocol: &str, host: &str) -> String {
    format!("protocol={protocol}\nhost={host}\n\n")
}

pub(super) fn alice() -> GitAccount {
    account("alice", ENDPOINT)
}

pub(super) fn bob() -> GitAccount {
    account("bob", ENDPOINT)
}

fn contains(output: Option<&String>, needle: &str) -> bool {
    output.is_some_and(|output| output.contains(needle))
}

#[test]
fn uses_the_repository_login_not_the_first_account_or_url_username() {
    let harness = Harness::new(&[alice(), bob()], &[repository(Some("bob"))]);
    let output = harness
        .get_with(
            foreground(),
            "protocol=https\nhost=github.com\nusername=alice\n\n",
        )
        .unwrap();
    assert_eq!(
        output,
        "protocol=https\nhost=github.com\nusername=bob\npassword=bob-token\n"
    );
}

#[test]
fn reads_the_current_assignment_and_token_on_every_request() {
    let harness = Harness::new(&[alice(), bob()], &[repository(Some("alice"))]);
    assert!(contains(harness.get("github.com").as_ref(), "alice-token"));
    *harness.accounts.repositories.lock().unwrap() = vec![repository(Some("bob"))];
    assert!(contains(harness.get("github.com").as_ref(), "bob-token"));
    let refreshed = GitAccount {
        token: "refreshed-token".to_owned(),
        ..bob()
    };
    *harness.accounts.accounts.lock().unwrap() = vec![refreshed];
    assert!(contains(
        harness.get("github.com").as_ref(),
        "refreshed-token"
    ));
}

#[test]
fn prompts_for_an_unassigned_repository_and_uses_the_explicit_choice() {
    let harness = Harness::new(&[alice(), bob()], &[repository(None)]);
    harness.prompt_answers(&[Some(identity("bob", ENDPOINT))]);
    assert!(contains(harness.get("github.com").as_ref(), "bob-token"));
    let prompts = harness.prompter.repository_prompts.lock().unwrap();
    assert_eq!(prompts.last().unwrap().login, None);
}

#[test]
fn associates_a_repository_whose_github_remote_was_not_recognized_yet() {
    let harness = Harness::new(&[alice(), bob()], &[local_repository()]);
    *harness.prompter.association.lock().unwrap() = Some(repository(None));
    harness.prompt_answers(&[Some(identity("bob", ENDPOINT))]);
    assert!(contains(harness.get("github.com").as_ref(), "bob-token"));
    let associations = harness.prompter.associations.lock().unwrap();
    assert_eq!(
        associations.as_slice(),
        [(local_repository(), ENDPOINT.to_owned())]
    );
}

#[test]
fn does_not_associate_a_repository_with_a_host_that_is_not_github() {
    let harness = Harness::new(&[alice()], &[local_repository()]);
    let stdin = "protocol=https\nhost=gitlab.example.com\nwwwauth[]=Basic realm=\"GitLab\"\n\n";
    assert_eq!(harness.get_with(background(), stdin), None);
    assert!(harness.prompter.associations.lock().unwrap().is_empty());
}

#[test]
fn preserves_a_missing_assignment_and_prompts_for_that_login() {
    let harness = Harness::new(&[alice()], &[repository(Some("bob"))]);
    assert_eq!(harness.get("github.com"), None);
    let prompts = harness.prompter.repository_prompts.lock().unwrap();
    assert_eq!(prompts.last().unwrap().login.as_deref(), Some("bob"));
}

#[test]
fn does_not_prompt_or_fall_back_during_background_work() {
    for login in [None, Some("bob")] {
        let harness = Harness::new(&[alice()], &[repository(login)]);
        assert_eq!(
            harness.get_with(background(), &request("https", "github.com")),
            None
        );
        assert!(
            harness
                .prompter
                .repository_prompts
                .lock()
                .unwrap()
                .is_empty()
        );
    }
}

#[test]
fn uses_the_fallback_account_only_for_an_untracked_path() {
    let harness = Harness::new(&[alice(), bob()], &[repository(Some("alice"))]);
    let stdin = request("https", "github.com");
    let with_fallback = harness.get_with(cloning(Some(identity("bob", ENDPOINT))), &stdin);
    assert!(contains(with_fallback.as_ref(), "bob-token"));
    assert_eq!(harness.get_with(cloning(None), &stdin), None);
}

#[test]
fn prefers_the_assigned_account_over_the_fallback_account() {
    let harness = Harness::new(&[alice(), bob()], &[repository(Some("alice"))]);
    let context = TokenContext {
        fallback_account: Some(identity("bob", ENDPOINT)),
        ..foreground()
    };
    let output = harness.get_with(context, &request("https", "github.com"));
    assert!(contains(output.as_ref(), "alice-token"));
}

#[test]
fn only_uses_a_signed_in_fallback_account() {
    let stdin = request("https", "github.com");
    let fallback = || cloning(Some(identity("Bob", ENDPOINT)));
    let signed_in = Harness::new(&[alice(), bob()], &[]);
    assert!(contains(
        signed_in.get_with(fallback(), &stdin).as_ref(),
        "bob-token"
    ));
    let signed_out = Harness::new(&[alice()], &[]);
    assert_eq!(signed_out.get_with(fallback(), &stdin), None);
}

#[test]
fn never_sends_the_account_to_a_different_endpoint() {
    let other = account("alice", "https://other.ghe.com/api/v3");
    let harness = Harness::new(&[alice(), other], &[repository(Some("alice"))]);
    assert_eq!(harness.get("other.ghe.com"), None);
}

#[test]
fn rejects_a_different_endpoint_returned_after_an_interactive_prompt() {
    let harness = Harness::new(&[alice()], &[repository(None)]);
    harness.prompt_answers(&[Some(identity("alice", "https://other.ghe.com/api/v3"))]);
    assert_eq!(harness.get("github.com"), None);
}

#[test]
fn never_sends_the_assigned_account_over_plain_http_or_to_another_port() {
    let harness = Harness::new(&[alice(), bob()], &[repository(Some("bob"))]);
    let plain = harness.get_with(background(), &request("http", "github.com"));
    assert!(!contains(plain.as_ref(), "bob-token"));
    let other_port = harness.get_with(background(), &request("https", "github.com:8443"));
    assert!(!contains(other_port.as_ref(), "bob-token"));
    assert!(contains(harness.get("github.com").as_ref(), "bob-token"));
}

#[test]
fn never_sends_the_fallback_account_over_plain_http() {
    let harness = Harness::new(&[alice(), bob()], &[]);
    let fallback = || TokenContext {
        is_background_task: true,
        ..cloning(Some(identity("bob", ENDPOINT)))
    };
    let plain = harness.get_with(fallback(), &request("http", "github.com"));
    assert!(!contains(plain.as_ref(), "bob-token"));
    let secure = harness.get_with(fallback(), &request("https", "github.com"));
    assert!(contains(secure.as_ref(), "bob-token"));
}

#[test]
fn holds_the_lease_under_the_token_until_git_exits() {
    let harness = Harness::new(&[alice()], &[repository(Some("alice"))]);
    let token = harness.token(foreground());
    let stdin = request("https", "github.com");
    assert!(contains(
        harness.run(&token, "get", &stdin).as_ref(),
        "alice-token"
    ));
    assert_eq!(
        harness.accounts.holders.lock().unwrap().as_slice(),
        [token.as_str().to_owned()]
    );
    assert_eq!(harness.accounts.released.load(Ordering::SeqCst), 0);
    harness.tokens.revoke(&token);
    assert_eq!(harness.accounts.released.load(Ordering::SeqCst), 1);
}

#[test]
fn records_the_endpoint_when_no_credential_is_found() {
    let harness = Harness::new(&[], &[]);
    let token = harness.token(background());
    assert_eq!(
        harness.run(&token, "get", &request("https", "github.com")),
        None
    );
    assert!(
        harness
            .tokens
            .has_rejected_credentials_for_endpoint(token.as_str(), "https://github.com/")
    );
}

#[test]
fn ignores_unknown_operations_and_revoked_tokens() {
    let harness = Harness::new(&[alice()], &[repository(Some("alice"))]);
    let token = harness.token(foreground());
    let stdin = request("https", "github.com");
    assert_eq!(harness.run(&token, "capability", &stdin), None);
    assert_eq!(harness.run(&token, "", &stdin), None);
    harness.tokens.revoke(&token);
    assert_eq!(harness.run(&token, "get", &stdin), None);
    assert!(harness.accounts.holders.lock().unwrap().is_empty());
}
