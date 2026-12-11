use std::{
    ffi::OsString,
    path::{Path, PathBuf},
    sync::Arc,
};

use super::{
    SshClient, TrampolineEnvironment, TrampolineEnvironmentOptions, config_parameters,
    git_user_agent,
};
use crate::{
    CommandFailure, EnvironmentMap, ExecutionEnvironment, ExecutionOutcome, ExecutionRequest,
    ExecutionSession, GitCommand, GitErrorKind, GitOutput,
    test_support::{block_on, empty_repository, git},
    trampoline::{
        accounts::CredentialLease, fakes::FakeSshSecrets, ssh_secrets::SshSecretKey,
        tokens::TrampolineTokens,
    },
};

const EXECUTABLE: &str = r"C:\Program Files\Desktop\desktop-trampoline.exe";
const HELPER_PARAMETERS: &str = r"'credential.helper=' 'credential.helper=!'\''C:/Program Files/Desktop/desktop-trampoline.exe'\'' --credential-helper'";
const PROMPTS_DISABLED: &str =
    "fatal: could not read Username for 'https://github.com': terminal prompts disabled\n";

struct Harness {
    tokens: TrampolineTokens,
    secrets: Arc<FakeSshSecrets>,
    environment: TrampolineEnvironment,
}

fn harness(ssh_client: SshClient) -> Harness {
    let tokens = TrampolineTokens::new();
    let secrets = Arc::new(FakeSshSecrets::default());
    let options = TrampolineEnvironmentOptions {
        trampoline_executable: PathBuf::from(EXECUTABLE),
        port: 4242,
        user_agent: "git/2.0 (GitHub Desktop/1.0; win32 x64)".to_owned(),
        ssh_client,
    };
    let environment = TrampolineEnvironment::new(tokens.clone(), options)
        .with_ssh_secret_store(Arc::<FakeSshSecrets>::clone(&secrets));
    Harness {
        tokens,
        secrets,
        environment,
    }
}

fn begin_with(
    harness: &Harness,
    environment: &EnvironmentMap,
    is_background_task: bool,
) -> Box<dyn ExecutionSession> {
    let request = ExecutionRequest {
        name: "fetch",
        path: Path::new("C:/repo"),
        is_background_task,
        environment,
        fallback_account: None,
    };
    harness.environment.begin(&request).unwrap()
}

fn begin(harness: &Harness) -> Box<dyn ExecutionSession> {
    begin_with(harness, &EnvironmentMap::default(), false)
}

fn value(session: &dyn ExecutionSession, name: &str) -> Option<OsString> {
    session
        .variables()
        .into_iter()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value)
}

fn outcome(error: Option<GitErrorKind>) -> ExecutionOutcome {
    ExecutionOutcome {
        exit_code: Some(128),
        error,
    }
}

fn failure(message: &str) -> CommandFailure {
    let output = GitOutput {
        stdout: Vec::new(),
        stderr: message.as_bytes().to_vec(),
        exit_code: 128,
        error: None,
        error_description: None,
        path: PathBuf::from("C:/repo"),
    };
    CommandFailure::new(output, vec!["fetch".to_owned()], message)
}

fn stored_passphrase(harness: &Harness, token: &str) -> SshSecretKey {
    let key = SshSecretKey::KeyPassphrase {
        key_path: "C:/Users/mona/.ssh/id_rsa".to_owned(),
    };
    let mut secrets = harness.secrets.secrets.lock().unwrap();
    secrets.insert(key.clone(), "passphrase".to_owned());
    harness
        .tokens
        .set_most_recent_ssh_secret(token, Some(key.clone()));
    key
}

#[test]
fn provides_the_variables_git_needs_to_reach_the_trampoline() {
    let harness = harness(SshClient::Bundled);
    let session = begin(&harness);
    let names: Vec<OsString> = session
        .variables()
        .into_iter()
        .map(|(key, _)| key)
        .collect();
    assert_eq!(
        names,
        [
            "DESKTOP_PORT",
            "DESKTOP_TRAMPOLINE_TOKEN",
            "GIT_ASKPASS",
            "GIT_CONFIG_PARAMETERS",
            "GIT_USER_AGENT",
            "SSH_ASKPASS",
            "DISPLAY"
        ]
    );
    let session = session.as_ref();
    assert_eq!(value(session, "DESKTOP_PORT").unwrap(), "4242");
    assert_eq!(value(session, "GIT_ASKPASS").unwrap(), "");
    assert_eq!(
        value(session, "GIT_CONFIG_PARAMETERS").unwrap(),
        HELPER_PARAMETERS
    );
    assert_eq!(
        value(session, "GIT_USER_AGENT").unwrap(),
        "git/2.0 (GitHub Desktop/1.0; win32 x64)"
    );
    assert_eq!(value(session, "SSH_ASKPASS").unwrap(), EXECUTABLE);
    assert_eq!(value(session, "DISPLAY").unwrap(), ".");
    let token = value(session, "DESKTOP_TRAMPOLINE_TOKEN").unwrap();
    assert!(harness.tokens.is_valid(token.to_str().unwrap()));
}

#[test]
fn uses_the_windows_ssh_client_when_asked_to() {
    let harness = harness(SshClient::WindowsOpenSsh);
    let session = begin(&harness);
    assert_eq!(
        value(session.as_ref(), "GIT_SSH_COMMAND").unwrap(),
        "C:/Windows/System32/OpenSSH/ssh.exe"
    );
}

#[test]
fn keeps_the_configuration_parameters_already_in_the_environment() {
    let harness = harness(SshClient::Bundled);
    let mut environment = EnvironmentMap::default();
    environment.set("GIT_CONFIG_PARAMETERS", "'core.hooksPath=C:/hooks'");
    let session = begin_with(&harness, &environment, false);
    assert_eq!(
        value(session.as_ref(), "GIT_CONFIG_PARAMETERS").unwrap(),
        format!("'core.hooksPath=C:/hooks' {HELPER_PARAMETERS}").as_str()
    );
    environment.set("GIT_CONFIG_PARAMETERS", "");
    let session = begin_with(&harness, &environment, false);
    assert_eq!(
        value(session.as_ref(), "GIT_CONFIG_PARAMETERS").unwrap(),
        HELPER_PARAMETERS
    );
}

#[test]
fn quotes_the_executable_for_the_shell_and_for_git() {
    let parameters = config_parameters(None, Path::new(r"C:\Users\O'Neil\desktop-trampoline.exe"));
    assert_eq!(
        parameters,
        r"'credential.helper=' 'credential.helper=!'\''C:/Users/O'\''\'\'''\''Neil/desktop-trampoline.exe'\'' --credential-helper'"
    );
}

#[test]
fn gives_each_command_its_own_token_with_its_context() {
    let harness = harness(SshClient::Bundled);
    let first = begin(&harness);
    let second = begin_with(&harness, &EnvironmentMap::default(), true);
    let first_token = value(first.as_ref(), "DESKTOP_TRAMPOLINE_TOKEN").unwrap();
    let second_token = value(second.as_ref(), "DESKTOP_TRAMPOLINE_TOKEN").unwrap();
    assert_ne!(first_token, second_token);
    let context = harness
        .tokens
        .context(second_token.to_str().unwrap())
        .unwrap();
    assert!(context.is_background_task);
    assert_eq!(context.path, Path::new("C:/repo"));
}

#[test]
fn revokes_the_token_when_the_command_finishes_or_is_abandoned() {
    let harness = harness(SshClient::Bundled);
    let finished = begin(&harness);
    let token = value(finished.as_ref(), "DESKTOP_TRAMPOLINE_TOKEN").unwrap();
    block_on(finished.finish(outcome(None)));
    assert!(!harness.tokens.is_valid(token.to_str().unwrap()));

    let abandoned = begin(&harness);
    let token = value(abandoned.as_ref(), "DESKTOP_TRAMPOLINE_TOKEN").unwrap();
    drop(abandoned);
    assert!(!harness.tokens.is_valid(token.to_str().unwrap()));
}

#[test]
fn releases_the_credential_leases_when_the_command_finishes() {
    let harness = harness(SshClient::Bundled);
    let session = begin(&harness);
    let token = value(session.as_ref(), "DESKTOP_TRAMPOLINE_TOKEN").unwrap();
    let released = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let flag = Arc::clone(&released);
    harness.tokens.hold_credential_lease(
        token.to_str().unwrap(),
        CredentialLease::new(move || flag.store(true, std::sync::atomic::Ordering::SeqCst)),
    );
    block_on(session.finish(outcome(None)));
    assert!(released.load(std::sync::atomic::Ordering::SeqCst));
}

#[test]
fn deletes_the_most_recent_ssh_secret_after_an_ssh_authentication_failure() {
    for error in [
        GitErrorKind::SshAuthenticationFailed,
        GitErrorKind::SshPermissionDenied,
    ] {
        let harness = harness(SshClient::Bundled);
        let session = begin(&harness);
        let token = value(session.as_ref(), "DESKTOP_TRAMPOLINE_TOKEN").unwrap();
        stored_passphrase(&harness, token.to_str().unwrap());
        block_on(session.finish(outcome(Some(error))));
        assert!(harness.secrets.secrets.lock().unwrap().is_empty());
    }
}

#[test]
fn keeps_the_ssh_secret_after_other_outcomes_and_background_failures() {
    let cases = [
        (false, None),
        (false, Some(GitErrorKind::HttpsAuthenticationFailed)),
        (true, Some(GitErrorKind::SshAuthenticationFailed)),
    ];
    for (is_background_task, error) in cases {
        let harness = harness(SshClient::Bundled);
        let session = begin_with(&harness, &EnvironmentMap::default(), is_background_task);
        let token = value(session.as_ref(), "DESKTOP_TRAMPOLINE_TOKEN").unwrap();
        let key = stored_passphrase(&harness, token.to_str().unwrap());
        block_on(session.finish(outcome(error)));
        assert!(harness.secrets.secrets.lock().unwrap().contains_key(&key));
    }
}

#[test]
fn describes_a_cancelled_credential_prompt_as_an_authentication_failure() {
    let harness = harness(SshClient::Bundled);
    let session = begin(&harness);
    let token = value(session.as_ref(), "DESKTOP_TRAMPOLINE_TOKEN").unwrap();
    assert_eq!(
        session.failure_description(&failure(PROMPTS_DISABLED)),
        None
    );
    harness
        .tokens
        .reject_credentials_for_endpoint(token.to_str().unwrap(), "https://github.com/");
    assert_eq!(
        session.failure_description(&failure("fatal: something else\n")),
        None
    );
    let description = session.failure_description(&failure(PROMPTS_DISABLED));
    assert!(description.unwrap().starts_with("Authentication failed."));
}

#[test]
fn installs_the_credential_helper_for_the_commands_git_runs() {
    let harness = harness(SshClient::Bundled);
    let repository = empty_repository();
    let git = git().with_execution_environment(Arc::new(harness.environment));
    let command = GitCommand::new("config", repository.path())
        .args(["config", "--get-all", "credential.helper"])
        .env("GIT_CONFIG_PARAMETERS", "'user.name=Mona'");
    let output = block_on(git.run(command)).unwrap();
    let text = output.stdout_text();
    let helpers: Vec<&str> = text.lines().rev().take(2).collect();
    assert_eq!(
        helpers,
        [
            "!'C:/Program Files/Desktop/desktop-trampoline.exe' --credential-helper",
            ""
        ]
    );
    let command = GitCommand::new("config", repository.path())
        .args(["config", "user.name"])
        .env("GIT_CONFIG_PARAMETERS", "'user.name=Mona'");
    assert_eq!(block_on(git.run(command)).unwrap().stdout_text(), "Mona\n");
    assert_eq!(
        format!("{:?}", harness.tokens),
        "TrampolineTokens { count: 0 }"
    );
}

#[test]
fn builds_the_user_agent_from_the_git_version() {
    let user_agent = block_on(git_user_agent(&git(), "3.5.0"));
    assert!(user_agent.starts_with("git/2."));
    assert!(user_agent.contains(" (GitHub Desktop/3.5.0; win32 "));
    assert!(user_agent.ends_with(')'));
    assert!(!user_agent.contains('\n'));
}
