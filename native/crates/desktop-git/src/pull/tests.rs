mod ahead_and_behind;
mod only_ahead;
mod only_behind;
mod submodules;

use std::sync::{Arc, Mutex};

use desktop_models::{PullProgress, Remote};

use super::{HookVerification, PullOptions, PullProgressCallback, pull};
use crate::{
    GitError, TaskOrigin, fetch,
    test_support::{
        TestRepository, block_on, empty_repository, git, make_commit, remote_named, setup_remote,
        switch_to,
    },
};

const FEATURE_BRANCH: &str = "this-is-a-feature";
const REMOTE_BRANCH: &str = "origin/this-is-a-feature";

struct PullOutcome {
    repository: TestRepository,
    previous_tip: String,
    new_tip: String,
}

fn origin() -> Remote {
    remote_named("origin", "file://")
}

fn create_repository(branch_name: &str) -> TestRepository {
    let repository = empty_repository();
    make_commit(&repository, &[("README.md", "# HELLO WORLD! \n")], "First!");
    make_commit(
        &repository,
        &[
            ("THING.md", "# HELLO WORLD! \nTHINGS GO HERE\n"),
            ("OTHER.md", "# HELLO WORLD! \nTHINGS GO HERE\n"),
        ],
        "Second!",
    );
    switch_to(&repository, branch_name);
    make_commit(&repository, &[("CONTRIBUTING.md", "")], "Added a new file");
    make_commit(
        &repository,
        &[("README.md", "things go here")],
        "Updated README",
    );
    repository
}

fn commit_to_remote(remote_repository: &TestRepository) {
    make_commit(
        remote_repository,
        &[("README.md", "# HELLO WORLD! \n WORDS GO HERE! \nLOL")],
        "Changed a file in the remote repository",
    );
}

fn commit_to_local(repository: &TestRepository) {
    make_commit(
        repository,
        &[(
            "CONTRIBUTING.md",
            "# HELLO WORLD! \nTHINGS GO HERE\nYES, THINGS",
        )],
        "Added a new file to the local repository",
    );
}

fn fetch_origin(repository: &TestRepository) {
    block_on(fetch(
        &git(),
        &repository.repository,
        &origin(),
        None,
        TaskOrigin::UserInitiated,
    ))
    .unwrap();
}

fn configure(repository: &TestRepository, config: &[(&str, &str)]) {
    for (key, value) in config {
        repository.git(&["config", key, value]);
    }
}

fn pull_origin(repository: &TestRepository) -> Result<(), GitError> {
    block_on(pull(
        &git(),
        &repository.repository,
        &origin(),
        PullOptions::default(),
    ))
}

fn pull_and_compare(repository: TestRepository) -> PullOutcome {
    let previous_tip = repository.tip();
    pull_origin(&repository).unwrap();
    let new_tip = repository.tip();
    PullOutcome {
        repository,
        previous_tip,
        new_tip,
    }
}

fn ahead_behind(repository: &TestRepository) -> (u32, u32) {
    let range = format!("{FEATURE_BRANCH}...{REMOTE_BRANCH}");
    let counts = repository.text(&["rev-list", "--left-right", "--count", &range]);
    let (ahead, behind) = counts.split_once('\t').unwrap();
    (ahead.parse().unwrap(), behind.parse().unwrap())
}

fn recorder() -> (Arc<Mutex<Vec<PullProgress>>>, PullProgressCallback) {
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&events);
    let callback: PullProgressCallback =
        Box::new(move |progress| sink.lock().unwrap().push(progress));
    (events, callback)
}

#[test]
fn pulls_updates_without_progress() {
    let fixture = setup_remote("origin");

    block_on(pull(
        &git(),
        &fixture.repository.repository,
        &fixture.remote,
        PullOptions::default(),
    ))
    .unwrap();

    assert_eq!(fixture.repository.tip(), fixture.upstream.tip());
}

#[test]
fn pulls_updates_with_progress() {
    let fixture = setup_remote("origin");
    let (events, callback) = recorder();
    let options = PullOptions {
        progress: Some(callback),
        hook_verification: HookVerification::Skip,
    };

    block_on(pull(
        &git(),
        &fixture.repository.repository,
        &fixture.remote,
        options,
    ))
    .unwrap();

    assert_eq!(fixture.repository.tip(), fixture.upstream.tip());
    let events = events.lock().unwrap();
    let first = events.first().unwrap();
    assert!(events.len() > 1);
    assert_eq!(first.step.title.as_deref(), Some("Pulling origin"));
    assert_eq!(first.step.description, None);
    assert!(first.step.value.abs() < f64::EPSILON);
    assert_eq!(first.remote, "origin");
    assert!(events.iter().skip(1).all(|event| {
        event.step.title.as_deref() == Some("Pulling origin") && event.step.description.is_some()
    }));
}
