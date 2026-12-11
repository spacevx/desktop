use desktop_models::{Remote, RemoteName};

use super::{branches_at, local_branch, name};
use crate::{
    BranchTracking, CheckoutOptions, checkout_branch, create_branch, delete_local_branch,
    delete_remote_branch,
    test_support::{TestRepository, block_on, fixture_repository, git, local_fork_of},
};

const BRANCH: &str = "test-branch";
const LOCAL_REFERENCE: &str = "refs/heads/test-branch";
const REMOTE_REFERENCE: &str = "refs/remotes/origin/test-branch";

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
