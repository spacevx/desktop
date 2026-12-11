use desktop_git::{BranchTracking, get_branches, get_stashes};
use desktop_models::{Branch, BranchKind, BranchName, Remote, RemoteName, Repository};
use desktop_storage::Database;
use futures_lite::future::block_on;

use super::{
    BranchDeletion, UpstreamDeletion, create_branch_from, create_tag_to_push, delete_branch,
    delete_tag_to_push, rename_branch_with_stash,
};
use crate::{
    BranchCreation, NetworkOperation, NetworkRequest, Storage, Tip, load_snapshot,
    run_network_operation_with_tags, stored_tags_to_push, test_support::TestRepository,
};

const NONE: [&str; 0] = [];

fn with_remote() -> (TestRepository, TestRepository, Remote) {
    let upstream = TestRepository::empty();
    upstream.write("README.md", "hello\n");
    upstream.commit_all("initial");
    upstream.run(&["config", "receive.denyCurrentBranch", "ignore"]);
    let test = TestRepository::empty();
    let url = upstream.path().to_string_lossy().into_owned();
    test.run(&["remote", "add", "origin", &url]);
    test.run(&["fetch", "origin"]);
    test.run(&["checkout", "-b", "main", "--track", "origin/main"]);
    let remote = Remote {
        name: RemoteName::new("origin").unwrap(),
        url,
    };
    (upstream, test, remote)
}

fn text(test: &TestRepository, arguments: &[&str]) -> String {
    test.run(arguments).stdout_text().trim().to_owned()
}

fn branch_named(test: &TestRepository, name: &str) -> Branch {
    let branches = block_on(get_branches(&test.git, &test.repository, &[])).unwrap();
    branches
        .into_iter()
        .find(|branch| branch.name.as_str() == name)
        .unwrap()
}

fn creation(name: &str, start_point: Option<&str>) -> BranchCreation {
    BranchCreation {
        name: BranchName::new(name).unwrap(),
        start_point: start_point.map(str::to_owned),
        tracking: BranchTracking::Default,
    }
}

fn storage() -> Storage {
    Storage::new(Database::open_in_memory().unwrap())
}

fn saved(test: &TestRepository) -> Repository {
    let mut repository = test.repository.clone();
    repository.id = 7;
    repository
}

#[test]
fn creates_a_branch_on_a_start_point_and_returns_it() {
    let test = TestRepository::empty();
    test.write("a.txt", "a\n");
    test.commit_all("first");
    let first = text(&test, &["rev-parse", "HEAD"]);
    test.write("a.txt", "b\n");
    test.commit_all("second");
    let created = block_on(create_branch_from(
        &test.git,
        &test.repository,
        &creation("topic", Some(&first)),
    ))
    .unwrap()
    .unwrap();
    assert_eq!(created.name.as_str(), "topic");
    assert_eq!(created.kind, BranchKind::Local);
    assert_eq!(created.tip.as_str(), first);
    assert_eq!(text(&test, &["branch", "--show-current"]), "main");
}

#[test]
fn renames_a_branch_and_moves_its_stash() {
    let test = TestRepository::empty();
    test.write("a.txt", "a\n");
    test.commit_all("first");
    test.run(&["checkout", "-b", "old-name"]);
    test.write("a.txt", "changed\n");
    test.run(&["stash", "push", "-m", "!!GitHub_Desktop<old-name>"]);
    let branch = branch_named(&test, "old-name");
    let new_name = BranchName::new("new-name").unwrap();
    block_on(rename_branch_with_stash(
        &test.git,
        &test.repository,
        &branch,
        &new_name,
    ))
    .unwrap();
    assert_eq!(text(&test, &["branch", "--show-current"]), "new-name");
    let stashes = block_on(get_stashes(&test.git, &test.repository)).unwrap();
    let names: Vec<&str> = stashes
        .desktop_entries
        .iter()
        .map(|entry| entry.branch_name.as_str())
        .collect();
    assert_eq!(names, ["new-name"]);
}

#[test]
fn deletes_the_current_branch_and_its_upstream() {
    let (upstream, test, remote) = with_remote();
    test.run(&["checkout", "-b", "feature"]);
    test.run(&["push", "-u", "origin", "feature"]);
    let feature = branch_named(&test, "feature");
    let main = branch_named(&test, "main");
    let deletion = BranchDeletion {
        branch: feature,
        upstream: UpstreamDeletion::Delete,
        checkout_first: Some(main),
        current_remote: Some(remote.clone()),
        remotes: vec![remote],
    };
    block_on(delete_branch(&test.git, &test.repository, &deletion)).unwrap();
    assert_eq!(text(&test, &["branch", "--show-current"]), "main");
    assert_eq!(text(&test, &["branch", "--list", "feature"]), "");
    assert_eq!(text(&upstream, &["branch", "--list", "feature"]), "");
}

#[test]
fn keeps_the_upstream_unless_asked() {
    let (upstream, test, remote) = with_remote();
    test.run(&["branch", "feature"]);
    test.run(&["push", "origin", "feature"]);
    let deletion = BranchDeletion {
        branch: branch_named(&test, "feature"),
        upstream: UpstreamDeletion::Keep,
        checkout_first: None,
        current_remote: Some(remote.clone()),
        remotes: vec![remote],
    };
    block_on(delete_branch(&test.git, &test.repository, &deletion)).unwrap();
    assert_eq!(text(&test, &["branch", "--list", "feature"]), "");
    assert_eq!(text(&upstream, &["branch", "--list", "feature"]), "feature");
}

#[test]
fn deletes_a_remote_branch_without_a_local_one() {
    let (upstream, test, remote) = with_remote();
    upstream.run(&["branch", "elsewhere"]);
    test.run(&["fetch", "origin"]);
    let deletion = BranchDeletion {
        branch: branch_named(&test, "origin/elsewhere"),
        upstream: UpstreamDeletion::Keep,
        checkout_first: None,
        current_remote: Some(remote),
        remotes: Vec::new(),
    };
    block_on(delete_branch(&test.git, &test.repository, &deletion)).unwrap();
    assert_eq!(text(&upstream, &["branch", "--list", "elsewhere"]), "");
}

#[test]
fn remembers_created_tags_until_they_are_pushed() {
    let (upstream, test, remote) = with_remote();
    let repository = saved(&test);
    let storage = storage();
    block_on(create_tag_to_push(
        &test.git,
        &storage,
        &repository,
        "v1",
        "HEAD",
    ))
    .unwrap();
    block_on(create_tag_to_push(
        &test.git,
        &storage,
        &repository,
        "v2",
        "HEAD",
    ))
    .unwrap();
    block_on(delete_tag_to_push(&test.git, &storage, &repository, "v2")).unwrap();
    assert_eq!(stored_tags_to_push(&storage, 7).unwrap(), ["v1"]);
    let snapshot = block_on(load_snapshot(&test.git, &repository)).unwrap();
    assert!(matches!(snapshot.tip, Tip::Valid(_)));
    let request = NetworkRequest {
        operation: NetworkOperation::Push,
        remote,
        tip: snapshot.tip,
        hooks: desktop_git::HookCallbacks::default(),
        tags: Vec::new(),
        force: desktop_git::ForcePush::Never,
    };
    let (sender, _receiver) = async_channel::unbounded();
    block_on(run_network_operation_with_tags(
        &test.git,
        &storage,
        &repository,
        request,
        sender,
    ))
    .unwrap();
    assert_eq!(text(&upstream, &["tag", "--list"]), "v1");
    assert_eq!(stored_tags_to_push(&storage, 7).unwrap(), NONE);
}
