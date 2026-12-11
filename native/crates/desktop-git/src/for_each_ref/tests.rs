use desktop_models::BranchKind;

use super::{get_branches, get_branches_differing_from_upstream};
use crate::test_support::{
    block_on, clone_of, empty_directory, empty_repository, fixture_repository, git,
};

#[test]
fn fetches_branches_using_for_each_ref() {
    let repository = fixture_repository("repo-with-many-refs");
    let branches: Vec<_> = block_on(get_branches(&git(), &repository.repository, &[]))
        .unwrap()
        .into_iter()
        .filter(|branch| branch.kind == BranchKind::Local)
        .collect();

    let expected = [
        (
            "commit-with-long-description",
            "dfa96676b65e1c0ed43ca25492252a5e384c8efd",
        ),
        (
            "commit-with-no-body",
            "49ec1e05f39eef8d1ab6200331a028fb3dd96828",
        ),
        ("master", "b9ccfc3307240b86447bca2bd6c51a4bb4ade493"),
    ];
    assert_eq!(branches.len(), expected.len());
    for (branch, (name, sha)) in branches.iter().zip(expected) {
        assert_eq!(branch.name.as_str(), name);
        assert_eq!(branch.upstream, None);
        assert_eq!(branch.tip.as_str(), sha);
        assert_eq!(branch.reference, format!("refs/heads/{name}"));
    }
}

#[test]
fn returns_no_branches_for_an_empty_repository() {
    let repository = empty_repository();
    let branches = block_on(get_branches(&git(), &repository.repository, &[])).unwrap();
    assert_eq!(branches.len(), 0);
}

#[test]
fn returns_no_branches_for_a_directory_without_a_git_directory() {
    let directory = empty_directory();
    let branches = block_on(get_branches(&git(), &directory.repository, &[])).unwrap();
    assert_eq!(branches.len(), 0);
}

#[test]
fn lists_only_the_requested_prefixes() {
    let repository = fixture_repository("repo-with-multiple-remotes");
    let prefixes = ["refs/remotes/bassoon"];
    let branches = block_on(get_branches(&git(), &repository.repository, &prefixes)).unwrap();
    assert_ne!(branches.len(), 0);
    for branch in &branches {
        assert_eq!(branch.kind, BranchKind::Remote);
        assert_eq!(branch.remote_name().unwrap().as_str(), "bassoon");
    }
}

#[test]
fn reads_the_upstream_and_leaves_out_symbolic_refs() {
    let source = empty_repository();
    source.write("tracked.txt", "committed\n");
    source.commit_all("commit");
    let repository = clone_of(&source);

    let branches = block_on(get_branches(&git(), &repository.repository, &[])).unwrap();
    let references: Vec<_> = branches
        .iter()
        .map(|branch| branch.reference.as_str())
        .collect();
    assert_eq!(
        references,
        ["refs/heads/master", "refs/remotes/origin/master"]
    );
    let upstream = branches[0].upstream.as_ref().unwrap();
    assert_eq!(upstream.as_str(), "origin/master");
    assert_eq!(branches[1].upstream, None);
}

#[test]
fn lists_branches_whose_name_reads_as_an_option() {
    let repository = empty_repository();
    repository.write("tracked.txt", "committed\n");
    repository.commit_all("commit");
    repository.git(&["update-ref", "refs/heads/--force", "HEAD"]);

    let branches = block_on(get_branches(&git(), &repository.repository, &[])).unwrap();
    let names: Vec<_> = branches.iter().map(|branch| branch.name.as_str()).collect();
    assert_eq!(names, ["--force", "master"]);
}

#[test]
fn filters_branches_differing_from_upstream_using_for_each_ref() {
    let repository = fixture_repository("repo-with-non-updated-branches");
    let branches = block_on(get_branches_differing_from_upstream(
        &git(),
        &repository.repository,
    ))
    .unwrap();

    let references: Vec<_> = branches
        .iter()
        .map(|branch| branch.reference.as_str())
        .collect();
    assert_eq!(references.len(), 3);
    assert!(references.contains(&"refs/heads/branch-behind"));
    assert!(references.contains(&"refs/heads/branch-ahead"));
    assert!(references.contains(&"refs/heads/branch-ahead-and-behind"));
    assert!(!references.contains(&"refs/heads/main"));
    assert!(!references.contains(&"refs/heads/branch-up-to-date"));
    for branch in &branches {
        assert_ne!(branch.sha, branch.upstream_sha);
        assert!(branch.upstream_reference.starts_with("refs/remotes/"));
    }
}

#[test]
fn returns_no_differing_branches_for_a_directory_without_a_git_directory() {
    let directory = empty_directory();
    let branches = block_on(get_branches_differing_from_upstream(
        &git(),
        &directory.repository,
    ))
    .unwrap();
    assert_eq!(branches.len(), 0);
}
