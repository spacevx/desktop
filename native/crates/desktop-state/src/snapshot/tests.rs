use desktop_models::{Branch, BranchKind, BranchName, CommitSha, Remote, RemoteName};
use futures_lite::future::block_on;

use super::{
    find_default_remote, load_snapshot, merge_remote_and_local_branches, pick_default_branch,
};
use crate::{Tip, test_support::TestRepository};

const SHA: &str = "0123456789abcdef0123456789abcdef01234567";

fn branch(name: &str, upstream: Option<&str>, kind: BranchKind) -> Branch {
    let prefix = match kind {
        BranchKind::Local => "refs/heads",
        BranchKind::Remote => "refs/remotes",
    };
    Branch {
        name: BranchName::new(name).unwrap(),
        upstream: upstream.map(|upstream| BranchName::new(upstream).unwrap()),
        tip: CommitSha::new(SHA).unwrap(),
        kind,
        reference: format!("{prefix}/{name}"),
    }
}

fn remote(name: &str) -> Remote {
    Remote {
        name: RemoteName::new(name).unwrap(),
        url: format!("https://example.com/{name}.git"),
    }
}

fn names(branches: &[Branch]) -> Vec<&str> {
    branches.iter().map(|branch| branch.name.as_str()).collect()
}

#[test]
fn prefers_origin_as_the_default_remote() {
    let remotes = [remote("fork"), remote("origin")];
    assert_eq!(
        find_default_remote(&remotes).unwrap().name.as_str(),
        "origin"
    );
    assert_eq!(
        find_default_remote(&[remote("fork")])
            .unwrap()
            .name
            .as_str(),
        "fork"
    );
    assert_eq!(find_default_remote(&[]), None);
}

#[test]
fn leaves_out_remote_branches_that_a_local_branch_tracks() {
    let merged = merge_remote_and_local_branches(vec![
        branch("origin/main", None, BranchKind::Remote),
        branch("main", Some("origin/main"), BranchKind::Local),
        branch("origin/feature", None, BranchKind::Remote),
        branch("topic", None, BranchKind::Local),
    ]);
    assert_eq!(names(&merged), ["main", "topic", "origin/feature"]);
}

#[test]
fn picks_the_local_branch_tracking_the_remote_head_first() {
    let branches = [
        branch("main", None, BranchKind::Local),
        branch("trunk", Some("origin/main"), BranchKind::Local),
        branch("origin/main", None, BranchKind::Remote),
    ];
    let picked = pick_default_branch(&branches, "main", Some("origin/main")).unwrap();
    assert_eq!(picked.name.as_str(), "trunk");
}

#[test]
fn prefers_the_tracking_branch_named_like_the_default() {
    let branches = [
        branch("trunk", Some("origin/main"), BranchKind::Local),
        branch("main", Some("origin/main"), BranchKind::Local),
        branch("copy", Some("origin/main"), BranchKind::Local),
    ];
    let picked = pick_default_branch(&branches, "main", Some("origin/main")).unwrap();
    assert_eq!(picked.name.as_str(), "main");
}

#[test]
fn falls_back_to_the_local_name_then_to_the_remote_branch() {
    let local = [branch("main", None, BranchKind::Local)];
    assert_eq!(
        pick_default_branch(&local, "main", None)
            .unwrap()
            .name
            .as_str(),
        "main"
    );
    let remote_only = [branch("origin/main", None, BranchKind::Remote)];
    let picked = pick_default_branch(&remote_only, "main", Some("origin/main")).unwrap();
    assert_eq!(picked.kind, BranchKind::Remote);
    assert_eq!(pick_default_branch(&remote_only, "main", None), None);
}

#[test]
fn loads_an_unborn_repository() {
    let test = TestRepository::empty();

    let snapshot = block_on(load_snapshot(&test.git, &test.repository)).unwrap();

    assert_eq!(
        snapshot.tip,
        Tip::Unborn {
            reference: "main".to_owned()
        }
    );
    assert_eq!(snapshot.branches.len(), 0);
    assert_eq!(snapshot.remotes.len(), 0);
    assert_eq!(snapshot.current_remote, None);
    assert_eq!(snapshot.last_fetched, None);
    assert_eq!(snapshot.commit_author.unwrap().name, "Test Author");
}

#[test]
fn loads_the_branch_changes_and_default_branch() {
    let test = TestRepository::empty();
    test.write("README.md", "hello\n");
    test.commit_all("initial");
    test.run(&["checkout", "-b", "feature"]);
    test.write("README.md", "changed\n");
    test.write("new.txt", "new\n");

    let snapshot = block_on(load_snapshot(&test.git, &test.repository)).unwrap();

    assert_eq!(snapshot.tip.branch().unwrap().name.as_str(), "feature");
    assert_eq!(names(&snapshot.branches), ["feature", "main"]);
    assert_eq!(snapshot.default_branch.unwrap().name.as_str(), "main");
    let status = snapshot.status.unwrap();
    let paths: Vec<_> = status
        .working_directory
        .files()
        .iter()
        .map(|file| file.path.as_str())
        .collect();
    assert_eq!(paths, ["README.md", "new.txt"]);
}

#[test]
fn loads_the_remote_the_current_branch_tracks() {
    let upstream = TestRepository::empty();
    upstream.write("README.md", "hello\n");
    upstream.commit_all("initial");
    let test = TestRepository::empty();
    let url = upstream.path().to_string_lossy().into_owned();
    test.run(&["remote", "add", "fork", "https://example.com/fork.git"]);
    test.run(&["remote", "add", "source", &url]);
    test.run(&["fetch", "source"]);
    test.run(&["checkout", "-b", "main", "--track", "source/main"]);

    let snapshot = block_on(load_snapshot(&test.git, &test.repository)).unwrap();

    assert_eq!(snapshot.current_remote.unwrap().name.as_str(), "source");
    assert!(snapshot.last_fetched.is_some());
    assert_eq!(names(&snapshot.branches), ["main"]);
}
