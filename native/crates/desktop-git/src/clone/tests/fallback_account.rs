use std::{
    ffi::OsString,
    sync::{Arc, Mutex},
};

use desktop_models::{AccountIdentity, CloneOptions};

use super::source_with_commit;
use crate::{
    BoxFuture, ExecutionEnvironment, ExecutionOutcome, ExecutionRequest, ExecutionSession,
    GitError, clone,
    test_support::{block_on, empty_directory, git},
};

const CLONE_OPERATION: &str = "clone";

#[derive(Default)]
struct RecordedAccounts(Mutex<Vec<Option<AccountIdentity>>>);

struct IdleSession;

impl ExecutionSession for IdleSession {
    fn variables(&self) -> Vec<(OsString, OsString)> {
        Vec::new()
    }

    fn finish(self: Box<Self>, _outcome: ExecutionOutcome) -> BoxFuture<'static, ()> {
        Box::pin(async {})
    }
}

impl ExecutionEnvironment for RecordedAccounts {
    fn begin(&self, request: &ExecutionRequest<'_>) -> Result<Box<dyn ExecutionSession>, GitError> {
        if request.name == CLONE_OPERATION {
            let account = request.fallback_account.cloned();
            self.0.lock().unwrap().push(account);
        }
        Ok(Box::new(IdleSession))
    }
}

fn fallback_accounts_seen_by_clone(options: &CloneOptions) -> Vec<Option<AccountIdentity>> {
    let source = source_with_commit();
    let parent = empty_directory();
    let recorder = Arc::new(RecordedAccounts::default());
    let environment: Arc<dyn ExecutionEnvironment> = Arc::<RecordedAccounts>::clone(&recorder);
    let git = git().with_execution_environment(environment);

    block_on(clone(
        &git,
        &source.path_text(),
        &parent.path().join("clone"),
        options,
        None,
    ))
    .unwrap();

    recorder.0.lock().unwrap().clone()
}

#[test]
fn passes_the_fallback_account_to_the_execution_environment() {
    let account = AccountIdentity {
        endpoint: "https://api.github.com".to_owned(),
        login: "bob".to_owned(),
    };
    let options = CloneOptions {
        fallback_account: Some(account.clone()),
        ..CloneOptions::default()
    };

    assert_eq!(fallback_accounts_seen_by_clone(&options), [Some(account)]);
}

#[test]
fn omits_the_fallback_account_for_an_unassigned_clone() {
    let options = CloneOptions::default();

    assert_eq!(fallback_accounts_seen_by_clone(&options), [None]);
}
