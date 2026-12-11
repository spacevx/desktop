#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "an integration test fails by panicking"
)]

mod server;

use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::Duration,
};

use async_io::Timer;
use desktop_git::{Git, GitCommand, GitError, GitInstallation};
use desktop_state::{
    CredentialPopup, CredentialServices, CredentialSetup, MemoryVault, SecretVault, Storage,
    key_for_endpoint,
};
use desktop_storage::{Database, preferences};
use futures_lite::future::{block_on, or};
use server::{DumbHttpRemote, MAIN_SHA};
use tempfile::TempDir;

const TRAMPOLINE: &str = env!("CARGO_BIN_EXE_desktop-trampoline");
const PROXY_VARIABLES: [&str; 6] = [
    "http_proxy",
    "HTTP_PROXY",
    "https_proxy",
    "HTTPS_PROXY",
    "all_proxy",
    "ALL_PROXY",
];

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

struct Harness {
    git: Git,
    storage: Storage,
    vault: Arc<MemoryVault>,
    prompts: async_channel::Receiver<CredentialPopup>,
    remote: DumbHttpRemote,
    home: TempDir,
    should_stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Harness {
    fn start() -> Self {
        let home = TempDir::new().unwrap();
        let config = home.path().join("gitconfig");
        fs::write(&config, "").unwrap();
        let git = Git::new(installation())
            .with_variable("GIT_CONFIG_GLOBAL", &config)
            .with_variable("GIT_CONFIG_NOSYSTEM", "1");
        let storage = Storage::new(Database::open_in_memory().unwrap());
        let vault = Arc::new(MemoryVault::default());
        let setup = CredentialSetup {
            git,
            storage: storage.clone(),
            vault: Arc::<MemoryVault>::clone(&vault),
            trampoline_executable: PathBuf::from(TRAMPOLINE),
            application_version: "0.0.0-test".to_owned(),
        };
        let (git, services) = block_on(CredentialServices::start(setup)).unwrap();
        let prompts = services.prompts();
        let should_stop = Arc::new(AtomicBool::new(false));
        let stop = Arc::clone(&should_stop);
        let thread = thread::spawn(move || {
            let stopped = async {
                while !stop.load(Ordering::SeqCst) {
                    Timer::after(Duration::from_millis(5)).await;
                }
                Ok(())
            };
            block_on(or(services.serve(), stopped)).unwrap();
        });
        Self {
            git,
            storage,
            vault,
            prompts,
            remote: DumbHttpRemote::start(),
            home,
            should_stop,
            thread: Some(thread),
        }
    }

    fn ls_remote(&self, origin: Origin) -> Result<String, GitError> {
        let mut command = GitCommand::new("ls-remote", self.home.path())
            .args(["ls-remote", "--", &self.remote.url()])
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("NO_PROXY", "127.0.0.1");
        for variable in PROXY_VARIABLES {
            command = command.env_remove(variable);
        }
        if origin == Origin::Background {
            command = command.background();
        }
        let output = block_on(self.git.run(command))?;
        Ok(output.stdout_text().into_owned())
    }

    fn answer_next_prompt(&self, answer: Answer) -> JoinHandle<CredentialPopup> {
        let prompts = self.prompts.clone();
        thread::spawn(move || {
            let popup = block_on(prompts.recv()).unwrap();
            if let CredentialPopup::GenericAuthentication(request) = &popup {
                match answer {
                    Answer::Credentials(login, password) => {
                        request.submit(login.to_owned(), password.to_owned());
                    }
                    Answer::Cancel => request.cancel(),
                }
            }
            popup
        })
    }

    fn stored_username(&self) -> Option<String> {
        let key = format!("genericGitAuth/username/{}", self.remote.endpoint());
        self.storage
            .run(|database| preferences::get_string(database, &key))
            .unwrap()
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Origin {
    User,
    Background,
}

#[derive(Clone, Copy)]
enum Answer {
    Credentials(&'static str, &'static str),
    Cancel,
}

#[test]
fn prompts_for_credentials_then_stores_them_for_the_next_command() {
    let harness = Harness::start();
    let interface = harness.answer_next_prompt(Answer::Credentials("mona", "hunter2"));
    let refs = harness.ls_remote(Origin::User).unwrap();
    assert_eq!(
        refs,
        format!("{MAIN_SHA}\tHEAD\n{MAIN_SHA}\trefs/heads/main\n")
    );
    let CredentialPopup::GenericAuthentication(request) = interface.join().unwrap() else {
        panic!("expected the generic authentication prompt");
    };
    assert_eq!(request.remote_url, harness.remote.endpoint());
    assert_eq!(request.username, None);
    assert_eq!(harness.stored_username().as_deref(), Some("mona"));
    let service = key_for_endpoint(&harness.remote.endpoint());
    assert_eq!(
        harness.vault.get(&service, "mona").unwrap().as_deref(),
        Some("hunter2")
    );
    let again = harness.ls_remote(Origin::Background).unwrap();
    assert_eq!(again, refs);
    assert!(harness.prompts.is_empty());
}

#[test]
fn reports_an_authentication_failure_when_the_prompt_is_cancelled() {
    let harness = Harness::start();
    let interface = harness.answer_next_prompt(Answer::Cancel);
    let error = harness.ls_remote(Origin::User).unwrap_err();
    interface.join().unwrap();
    let failure = error.failure().unwrap();
    assert!(failure.message.starts_with("Authentication failed."));
    assert_eq!(harness.stored_username(), None);
    assert!(harness.remote.rejected.load(Ordering::SeqCst) >= 1);
}

#[test]
fn rejects_wrong_credentials_and_forgets_them() {
    let harness = Harness::start();
    let interface = harness.answer_next_prompt(Answer::Credentials("mona", "wrong"));
    assert!(harness.ls_remote(Origin::User).is_err());
    interface.join().unwrap();
    let service = key_for_endpoint(&harness.remote.endpoint());
    assert_eq!(harness.vault.get(&service, "mona").unwrap(), None);
    assert_eq!(harness.stored_username(), None);
}

#[test]
fn never_prompts_during_background_work() {
    let harness = Harness::start();
    assert!(harness.ls_remote(Origin::Background).is_err());
    assert!(harness.prompts.is_empty());
}
