mod fast_forward;
mod submodules;

use std::sync::{Arc, Mutex};

use desktop_models::FetchProgress;

use super::{FetchProgressCallback, TaskOrigin, fetch, fetch_refspec};
use crate::test_support::{block_on, git, remote_named, setup_remote};

const REMOTE_NAMES: [&str; 2] = ["origin", "renamed-remote"];

fn recorder() -> (Arc<Mutex<Vec<FetchProgress>>>, FetchProgressCallback) {
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&events);
    let callback: FetchProgressCallback =
        Box::new(move |progress| sink.lock().unwrap().push(progress));
    (events, callback)
}

#[test]
fn fetches_updates_without_progress() {
    for remote_name in REMOTE_NAMES {
        let fixture = setup_remote(remote_name);

        block_on(fetch(
            &git(),
            &fixture.repository.repository,
            &fixture.remote,
            None,
            TaskOrigin::UserInitiated,
        ))
        .unwrap();

        let tracking = format!("refs/remotes/{remote_name}/master");
        assert_eq!(fixture.repository.sha_of(&tracking), fixture.upstream.tip());
    }
}

#[test]
fn fetches_updates_with_progress() {
    for remote_name in REMOTE_NAMES {
        let fixture = setup_remote(remote_name);
        let (events, callback) = recorder();

        block_on(fetch(
            &git(),
            &fixture.repository.repository,
            &fixture.remote,
            Some(callback),
            TaskOrigin::Background,
        ))
        .unwrap();

        let tracking = format!("refs/remotes/{remote_name}/master");
        assert_eq!(fixture.repository.sha_of(&tracking), fixture.upstream.tip());
        let events = events.lock().unwrap();
        let first = events.first().unwrap();
        assert!(events.len() > 1);
        let title = format!("Fetching {remote_name}");
        assert_eq!(first.remote, remote_name);
        assert_eq!(first.step.title.as_deref(), Some(title.as_str()));
        assert_eq!(first.step.description, None);
        assert!(first.step.value.abs() < f64::EPSILON);
        assert!(events.iter().skip(1).all(|event| {
            event.step.title.as_deref() == Some(title.as_str()) && event.step.description.is_some()
        }));
    }
}

#[test]
fn fetches_an_explicit_refspec() {
    for remote_name in REMOTE_NAMES {
        let fixture = setup_remote(remote_name);
        let refspec = format!("refs/heads/master:refs/remotes/{remote_name}/explicit");

        block_on(fetch_refspec(
            &git(),
            &fixture.repository.repository,
            &fixture.remote,
            &refspec,
        ))
        .unwrap();

        let explicit = format!("refs/remotes/{remote_name}/explicit");
        assert_eq!(fixture.repository.sha_of(&explicit), fixture.upstream.tip());
    }
}

#[test]
fn rejects_an_unknown_remote_during_fetch() {
    for is_reporting_progress in [false, true] {
        let fixture = setup_remote("origin");
        let before = fixture.repository.sha_of("refs/remotes/origin/master");
        let remote = remote_named("unknown-remote", &fixture.upstream.path_text());
        let (events, callback) = recorder();

        let error = block_on(fetch(
            &git(),
            &fixture.repository.repository,
            &remote,
            is_reporting_progress.then_some(callback),
            TaskOrigin::UserInitiated,
        ))
        .unwrap_err();

        let stderr = error.failure().unwrap().output.stderr_text().into_owned();
        assert!(stderr.contains("'unknown-remote'"));
        assert_eq!(
            fixture.repository.sha_of("refs/remotes/origin/master"),
            before
        );
        assert_eq!(
            events.lock().unwrap().len(),
            usize::from(is_reporting_progress)
        );
    }
}

#[test]
fn leaves_origin_unchanged_when_fetching_a_refspec_from_an_unknown_remote() {
    let fixture = setup_remote("origin");
    let before = fixture.repository.sha_of("refs/remotes/origin/master");
    let remote = remote_named("unknown-remote", &fixture.upstream.path_text());

    block_on(fetch_refspec(
        &git(),
        &fixture.repository.repository,
        &remote,
        "origin",
    ))
    .unwrap();

    assert_eq!(
        fixture.repository.sha_of("refs/remotes/origin/master"),
        before
    );
}
