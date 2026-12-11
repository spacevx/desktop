#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "an integration test fails by panicking"
)]

mod stores;

use std::{
    fs,
    io::Write,
    path::Path,
    process::{Command, Output, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::Duration,
};

use async_io::Timer;
use desktop_git::{
    AskpassHandler, CREDENTIAL_HELPER_ARGUMENT, CredentialHelperHandler, CredentialHelperStores,
    Git, GitCommand, GitInstallation, SshClient, TokenContext, TrampolineCommandIdentifier,
    TrampolineEnvironment, TrampolineEnvironmentOptions, TrampolineServer, TrampolineTokens,
    git_user_agent,
};
use futures_lite::future::{block_on, or};
use tempfile::TempDir;

use stores::{CancellingPrompter, MemoryCredentials, SignedOut, StoredPassword};

const TRAMPOLINE: &str = env!("CARGO_BIN_EXE_desktop-trampoline");
const ENDPOINT: &str = "https://git.example.com/";
const REQUEST: &str = "protocol=https\nhost=git.example.com\n\n";
const PASSWORD_PROMPT: &str = "git@example.com's password: ";

struct Harness {
    git: Git,
    tokens: TrampolineTokens,
    credentials: Arc<MemoryCredentials>,
    prompter: Arc<CancellingPrompter>,
    port: u16,
    home: TempDir,
    should_stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Harness {
    fn start() -> Self {
        Self::start_with(Path::new(TRAMPOLINE))
    }

    fn start_with(executable: &Path) -> Self {
        let tokens = TrampolineTokens::new();
        let credentials = Arc::new(MemoryCredentials::default());
        let prompter = Arc::new(CancellingPrompter::default());
        let stores = CredentialHelperStores {
            accounts: Arc::new(SignedOut),
            credentials: Arc::<MemoryCredentials>::clone(&credentials),
            prompter: Arc::<CancellingPrompter>::clone(&prompter),
        };
        let askpass = AskpassHandler::new(
            tokens.clone(),
            Arc::<CancellingPrompter>::clone(&prompter),
            Arc::new(StoredPassword),
        );
        let server = block_on(TrampolineServer::bind(tokens.clone()))
            .unwrap()
            .with_handler(TrampolineCommandIdentifier::Askpass, Arc::new(askpass))
            .with_handler(
                TrampolineCommandIdentifier::CredentialHelper,
                Arc::new(CredentialHelperHandler::new(tokens.clone(), stores)),
            );
        let port = server.port();
        let should_stop = Arc::new(AtomicBool::new(false));
        let stop = Arc::clone(&should_stop);
        let thread = thread::spawn(move || {
            let stopped = async {
                while !stop.load(Ordering::SeqCst) {
                    Timer::after(Duration::from_millis(5)).await;
                }
                Ok(())
            };
            block_on(or(server.serve(), stopped)).unwrap();
        });
        let home = TempDir::new().unwrap();
        let git = git_with_trampoline(&tokens, port, home.path(), executable);
        Self {
            git,
            tokens,
            credentials,
            prompter,
            port,
            home,
            should_stop,
            thread: Some(thread),
        }
    }

    fn credential(&self, operation: &str, input: &str) -> Result<String, desktop_git::GitError> {
        let command = GitCommand::new("credential", self.home.path())
            .args(["credential", operation])
            .stdin(input)
            .env("GIT_TERMINAL_PROMPT", "0");
        let output = block_on(self.git.run(command))?;
        Ok(output.stdout_text().into_owned())
    }

    fn store(&self, login: &str, password: &str) {
        self.credentials
            .passwords
            .lock()
            .unwrap()
            .insert(ENDPOINT.to_owned(), (login.to_owned(), password.to_owned()));
    }

    fn stored(&self) -> Option<(String, String)> {
        self.credentials
            .passwords
            .lock()
            .unwrap()
            .get(ENDPOINT)
            .cloned()
    }

    fn askpass(&self, token: &str, prompt: &str) -> Output {
        let mut child = Command::new(TRAMPOLINE)
            .arg(prompt)
            .env("DESKTOP_PORT", self.port.to_string())
            .env("DESKTOP_TRAMPOLINE_TOKEN", token)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut input = child.stdin.take().unwrap();
        let _closed_early = input.write_all(b"never read\n");
        drop(input);
        child.wait_with_output().unwrap()
    }
}

impl Drop for Harness {
    fn drop(&mut self) {
        self.should_stop.store(true, Ordering::SeqCst);
        if let Some(thread) = self.thread.take() {
            let _stopped = thread.join();
        }
    }
}

fn installation() -> GitInstallation {
    let vendored = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap()
        .join("vendor")
        .join("git");
    GitInstallation::locate()
        .or_else(|_| GitInstallation::at(vendored))
        .expect("run `cargo xtask fetch-git` before the Git tests")
}

fn git_with_trampoline(
    tokens: &TrampolineTokens,
    port: u16,
    home: &Path,
    executable: &Path,
) -> Git {
    let config = home.join("gitconfig");
    fs::write(&config, "").unwrap();
    let git = Git::new(installation())
        .with_variable("GIT_CONFIG_GLOBAL", &config)
        .with_variable("GIT_CONFIG_NOSYSTEM", "1");
    let options = TrampolineEnvironmentOptions {
        trampoline_executable: executable.to_path_buf(),
        port,
        user_agent: block_on(git_user_agent(&git, "0.0.0-test")),
        ssh_client: SshClient::Bundled,
    };
    let environment = TrampolineEnvironment::new(tokens.clone(), options);
    git.with_execution_environment(Arc::new(environment))
}

fn no_token_is_left(tokens: &TrampolineTokens) -> bool {
    format!("{tokens:?}").contains("count: 0")
}

#[test]
fn git_gets_a_stored_credential_through_the_trampoline() {
    let harness = Harness::start();
    harness.store("mona", "hunter2");
    let output = harness.credential("fill", REQUEST).unwrap();
    assert!(output.contains("protocol=https\n"));
    assert!(output.contains("host=git.example.com\n"));
    assert!(output.contains("username=mona\n"));
    assert!(output.contains("password=hunter2\n"));
    assert_eq!(harness.prompter.prompts.load(Ordering::SeqCst), 0);
    assert!(no_token_is_left(&harness.tokens));
}

#[test]
fn git_stores_and_erases_a_credential_through_the_trampoline() {
    let harness = Harness::start();
    let credential = "protocol=https\nhost=git.example.com\nusername=mona\npassword=hunter2\n\n";
    harness.credential("approve", credential).unwrap();
    assert_eq!(
        harness.stored(),
        Some(("mona".to_owned(), "hunter2".to_owned()))
    );
    let filled = harness.credential("fill", REQUEST).unwrap();
    assert!(filled.contains("password=hunter2\n"));
    harness.credential("reject", credential).unwrap();
    assert_eq!(harness.stored(), None);
    assert!(no_token_is_left(&harness.tokens));
}

#[test]
fn git_reports_an_authentication_failure_when_no_credential_is_provided() {
    let harness = Harness::start();
    let error = harness.credential("fill", REQUEST).unwrap_err();
    assert_eq!(harness.prompter.prompts.load(Ordering::SeqCst), 1);
    let failure = error.failure().unwrap();
    assert!(!failure.is_raw_message);
    assert!(failure.message.starts_with("Authentication failed."));
    assert!(
        failure
            .output
            .stderr_text()
            .contains("terminal prompts disabled")
    );
    assert!(no_token_is_left(&harness.tokens));
}

#[test]
fn runs_a_trampoline_installed_in_a_directory_with_spaces_and_quotes() {
    let directory = TempDir::new().unwrap();
    let installation = directory.path().join("it's a $HOME directory");
    fs::create_dir_all(&installation).unwrap();
    let executable = installation.join("desktop trampoline.exe");
    fs::copy(TRAMPOLINE, &executable).unwrap();
    let harness = Harness::start_with(&executable);
    harness.store("mona", "hunter2");
    let output = harness.credential("fill", REQUEST).unwrap();
    assert!(output.contains("username=mona\npassword=hunter2\n"));
}

#[test]
fn never_prompts_for_a_background_command() {
    let harness = Harness::start();
    let command = GitCommand::new("credential", harness.home.path())
        .args(["credential", "fill"])
        .stdin(REQUEST)
        .env("GIT_TERMINAL_PROMPT", "0")
        .background();
    assert!(block_on(harness.git.run(command)).is_err());
    assert_eq!(harness.prompter.prompts.load(Ordering::SeqCst), 0);
}

#[test]
fn answers_an_ssh_prompt_for_a_valid_token_only() {
    let harness = Harness::start();
    let token = harness.tokens.request(TokenContext {
        path: harness.home.path().to_path_buf(),
        is_background_task: false,
        fallback_account: None,
    });
    let answered = harness.askpass(token.as_str(), PASSWORD_PROMPT);
    assert_eq!(answered.status.code(), Some(0));
    assert_eq!(answered.stdout, b"stored-secret");
    let ignored = harness.askpass(token.as_str(), "Username for 'https://example.com': ");
    assert_eq!(ignored.status.code(), Some(0));
    assert_eq!(ignored.stdout, b"");
    let forged = harness.askpass("00000000-0000-4000-8000-000000000000", PASSWORD_PROMPT);
    assert_eq!(forged.stdout, b"");
    harness.tokens.revoke(&token);
    let revoked = harness.askpass(token.as_str(), PASSWORD_PROMPT);
    assert_eq!(revoked.status.code(), Some(0));
    assert_eq!(revoked.stdout, b"");
}

#[test]
fn agrees_with_the_environment_on_the_credential_helper_argument() {
    let harness = Harness::start();
    let token = harness.tokens.request(TokenContext {
        path: harness.home.path().to_path_buf(),
        is_background_task: true,
        fallback_account: None,
    });
    harness.store("mona", "hunter2");
    let mut child = Command::new(TRAMPOLINE)
        .args([CREDENTIAL_HELPER_ARGUMENT, "get"])
        .env("DESKTOP_PORT", harness.port.to_string())
        .env("DESKTOP_TRAMPOLINE_TOKEN", token.as_str())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    input.write_all(REQUEST.as_bytes()).unwrap();
    drop(input);
    let output = child.wait_with_output().unwrap();
    assert_eq!(
        output.stdout,
        b"protocol=https\nhost=git.example.com\nusername=mona\npassword=hunter2\n"
    );
}
