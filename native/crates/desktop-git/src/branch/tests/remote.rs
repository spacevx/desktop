use desktop_models::{BranchName, Remote, RemoteName};

use super::{branches_at, local_branch, name};
use crate::{
    BranchTracking, CheckoutOptions, TaskOrigin, checkout_branch, create_branch,
    delete_local_branch, delete_remote_branch, fetch,
    test_support::{
        TestRepository, block_on, fixture_repository, git, local_fork_of, setup_remote,
    },
};

const BRANCH: &str = "test-branch";
const LOCAL_REFERENCE: &str = "refs/heads/test-branch";
const REMOTE_REFERENCE: &str = "refs/remotes/origin/test-branch";
const REMOTE_NAMES: [&str; 2] = ["origin", "--remote"];

fn remote_with_checked_out_fork() -> (TestRepository, TestRepository) {
    let remote = fixture_repository("test-repo");
    block_on(create_branch(
        &git(),
        &remote.repository,
        &name(BRANCH),
        None,
        BranchTracking::Default,
    ))
    .unwrap();
    assert_eq!(branches_at(&remote, LOCAL_REFERENCE).len(), 1);

    let local = local_fork_of(&remote);
    let remote_branch = branches_at(&local, REMOTE_REFERENCE).remove(0);
    block_on(checkout_branch(
        &git(),
        &local.repository,
        &remote_branch,
        CheckoutOptions::default(),
    ))
    .unwrap();
    local.git(&["checkout", "-"]);

    assert_eq!(branches_at(&local, LOCAL_REFERENCE).len(), 1);
    assert_eq!(branches_at(&remote, LOCAL_REFERENCE).len(), 1);
    (remote, local)
}

fn delete_upstream_of_local_branch(local: &TestRepository) {
    let local_branch = local_branch(local, BRANCH);
    let remote = Remote {
        name: RemoteName::new(local_branch.upstream_remote_name().unwrap().as_str()).unwrap(),
        url: String::new(),
    };
    block_on(delete_remote_branch(
        &git(),
        &local.repository,
        &remote,
        local_branch.upstream_without_remote().unwrap(),
    ))
    .unwrap();
}

#[test]
fn deletes_the_upstream_branch_of_a_local_branch() {
    let (remote, local) = remote_with_checked_out_fork();

    delete_upstream_of_local_branch(&local);

    assert_eq!(branches_at(&local, LOCAL_REFERENCE).len(), 1);
    assert_eq!(branches_at(&local, REMOTE_REFERENCE).len(), 0);
    assert_eq!(branches_at(&remote, LOCAL_REFERENCE).len(), 0);
}

#[test]
fn handles_the_attempted_delete_of_a_removed_remote_branch() {
    let (remote, local) = remote_with_checked_out_fork();
    let upstream_branch = branches_at(&remote, LOCAL_REFERENCE).remove(0);
    block_on(delete_local_branch(
        &git(),
        &remote.repository,
        &upstream_branch.name,
    ))
    .unwrap();
    assert_eq!(branches_at(&remote, LOCAL_REFERENCE).len(), 0);

    delete_upstream_of_local_branch(&local);

    assert_eq!(branches_at(&local, REMOTE_REFERENCE).len(), 0);
    assert_eq!(branches_at(&remote, LOCAL_REFERENCE).len(), 0);
}

#[test]
fn deletes_a_remote_branch_and_its_tracking_reference() {
    for remote_name in REMOTE_NAMES {
        let fixture = setup_remote(remote_name);
        fixture.upstream.git(&["branch", "topic"]);
        block_on(fetch(
            &git(),
            &fixture.repository.repository,
            &fixture.remote,
            None,
            TaskOrigin::UserInitiated,
        ))
        .unwrap();
        let tracking = format!("refs/remotes/{remote_name}/topic");
        assert_eq!(
            fixture.repository.sha_of(&tracking),
            fixture.upstream.sha_of("refs/heads/topic")
        );

        block_on(delete_remote_branch(
            &git(),
            &fixture.repository.repository,
            &fixture.remote,
            "topic",
        ))
        .unwrap();

        for (repository, reference) in [
            (&fixture.upstream, "refs/heads/topic"),
            (&fixture.repository, tracking.as_str()),
        ] {
            let lookup = repository.run(&["show-ref", "--verify", "--quiet", reference], &[0, 1]);
            assert_eq!(lookup.exit_code, 1);
        }
    }
}

fn creates_a_branch_from_a_remote_reference(remote_name: &str, tracking: BranchTracking) {
    let fixture = setup_remote(remote_name);
    let repository = &fixture.repository;
    repository.git(&["config", "branch.autoSetupMerge", "true"]);
    let start_point = format!("{remote_name}/master");
    let expected = repository.sha_of(&format!("refs/remotes/{start_point}"));

    block_on(create_branch(
        &git(),
        &repository.repository,
        &name("from-remote"),
        Some(&start_point),
        tracking,
    ))
    .unwrap();

    let branch = local_branch(repository, "from-remote");
    assert_eq!(branch.tip.as_str(), expected);
    let upstream = branch.upstream.as_ref().map(BranchName::as_str);
    match tracking {
        BranchTracking::Default => assert_eq!(upstream, Some(start_point.as_str())),
        BranchTracking::NoTrack => assert_eq!(upstream, None),
    }
}

#[test]
fn creates_a_tracking_branch_from_a_remote_reference() {
    for remote_name in REMOTE_NAMES {
        creates_a_branch_from_a_remote_reference(remote_name, BranchTracking::Default);
    }
}

#[test]
fn creates_a_branch_from_a_remote_reference_without_tracking() {
    for remote_name in REMOTE_NAMES {
        creates_a_branch_from_a_remote_reference(remote_name, BranchTracking::NoTrack);
    }
}
