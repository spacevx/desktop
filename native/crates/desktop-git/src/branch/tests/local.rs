use desktop_models::{BranchKind, BranchName};

use super::{branches_at, current_branch, local_branch, name};
use crate::{
    BranchTracking, GitErrorKind, RenameForce, create_branch, delete_local_branch,
    get_branch_names, get_branches_pointed_at, get_merged_branches, rename_branch,
    test_support::{TestRepository, block_on, clone_of, empty_repository, fixture_repository, git},
};

fn create(repository: &TestRepository, branch_name: &str) {
    let tracking = BranchTracking::Default;
    block_on(create_branch(
        &git(),
        &repository.repository,
        &name(branch_name),
        None,
        tracking,
    ))
    .unwrap();
}

fn pointed_at(repository: &TestRepository, commitish: &str) -> Option<Vec<String>> {
    block_on(get_branches_pointed_at(
        &git(),
        &repository.repository,
        commitish,
    ))
    .unwrap()
}

fn resolve(repository: &TestRepository, revision: &str) -> String {
    let output = repository.git(&["rev-parse", "--verify", revision]);
    output.stdout_text().trim().to_owned()
}

fn names(repository: &TestRepository) -> Vec<String> {
    block_on(get_branch_names(&git(), &repository.repository)).unwrap()
}

#[test]
fn returns_the_current_branch_when_on_a_valid_head() {
    let repository = fixture_repository("repo-with-many-refs");
    let branch = current_branch(&repository);
    assert_eq!(branch.name.as_str(), "commit-with-long-description");
    assert_eq!(branch.kind, BranchKind::Local);
    assert_eq!(
        branch.tip.as_str(),
        "dfa96676b65e1c0ed43ca25492252a5e384c8efd"
    );
}

#[test]
fn returns_a_non_origin_remote() {
    let repository = fixture_repository("repo-with-multiple-remotes");
    let branch = current_branch(&repository);
    assert_eq!(branch.upstream_remote_name().unwrap().as_str(), "bassoon");
}

#[test]
fn returns_the_upstream_name_without_the_remote_prefix() {
    let repository = fixture_repository("repo-with-multiple-remotes");
    let branch = current_branch(&repository);
    assert_eq!(branch.upstream_remote_name().unwrap().as_str(), "bassoon");
    assert_eq!(branch.upstream.as_ref().unwrap().as_str(), "bassoon/master");
    assert_eq!(branch.upstream_without_remote(), Some("master"));
}

#[test]
fn finds_one_branch_name_pointing_at_a_commit() {
    let repository = fixture_repository("test-repo");
    assert_eq!(pointed_at(&repository, "HEAD").unwrap(), ["master"]);
}

#[test]
fn finds_no_branch_names_pointing_at_a_commit() {
    let repository = fixture_repository("test-repo");
    assert_eq!(pointed_at(&repository, "HEAD^").unwrap().len(), 0);
}

#[test]
fn returns_nothing_for_a_malformed_committish() {
    let repository = fixture_repository("test-repo");
    assert_eq!(pointed_at(&repository, "MERGE_HEAD"), None);
}

#[test]
fn finds_multiple_branch_names_pointing_at_a_commit() {
    let repository = fixture_repository("repo-with-multiple-remotes");
    create(&repository, "other-branch");
    let branches = pointed_at(&repository, "HEAD").unwrap();
    assert_eq!(branches.len(), 2);
    assert!(branches.contains(&"other-branch".to_owned()));
    assert!(branches.contains(&"master".to_owned()));
}

#[test]
fn deletes_local_branches() {
    let repository = fixture_repository("test-repo");
    create(&repository, "test-branch");
    let reference = "refs/heads/test-branch";
    let branch = branches_at(&repository, reference).remove(0);
    assert_eq!(branches_at(&repository, reference).len(), 1);

    block_on(delete_local_branch(
        &git(),
        &repository.repository,
        &branch.name,
    ))
    .unwrap();

    assert_eq!(branches_at(&repository, reference).len(), 0);
}

#[test]
fn creates_a_branch_from_a_start_point() {
    let repository = fixture_repository("test-repo");
    block_on(create_branch(
        &git(),
        &repository.repository,
        &name("from-parent"),
        Some("HEAD^"),
        BranchTracking::Default,
    ))
    .unwrap();
    let branch = local_branch(&repository, "from-parent");
    assert_eq!(branch.tip.as_str(), resolve(&repository, "HEAD^"));
    assert_eq!(resolve(&repository, "HEAD"), resolve(&repository, "master"));
}

#[test]
fn tracks_a_remote_start_point_unless_told_not_to() {
    let source = empty_repository();
    source.write("tracked.txt", "committed\n");
    source.commit_all("commit");
    let repository = clone_of(&source);
    for (branch_name, tracking, upstream) in [
        ("tracking", BranchTracking::Default, Some("origin/master")),
        ("standalone", BranchTracking::NoTrack, None),
    ] {
        block_on(create_branch(
            &git(),
            &repository.repository,
            &name(branch_name),
            Some("origin/master"),
            tracking,
        ))
        .unwrap();
        let branch = local_branch(&repository, branch_name);
        assert_eq!(branch.upstream.as_ref().map(BranchName::as_str), upstream);
    }
}

#[test]
fn lists_the_names_of_local_branches() {
    let repository = fixture_repository("repo-with-many-refs");
    assert_eq!(
        names(&repository),
        [
            "commit-with-long-description",
            "commit-with-no-body",
            "master"
        ]
    );
}

#[test]
fn renames_a_branch() {
    let repository = fixture_repository("test-repo");
    create(&repository, "before");
    let branch = local_branch(&repository, "before");
    block_on(rename_branch(
        &git(),
        &repository.repository,
        &branch,
        &name("after"),
        RenameForce::default(),
    ))
    .unwrap();
    assert_eq!(names(&repository), ["after", "master"]);
    assert_eq!(local_branch(&repository, "after").tip, branch.tip);
}

#[test]
fn renames_a_branch_when_only_the_case_of_its_name_changes() {
    let repository = fixture_repository("test-repo");
    create(&repository, "feature");
    let branch = local_branch(&repository, "feature");
    block_on(rename_branch(
        &git(),
        &repository.repository,
        &branch,
        &name("Feature"),
        RenameForce::default(),
    ))
    .unwrap();
    assert_eq!(names(&repository), ["Feature", "master"]);
}

#[test]
fn refuses_to_rename_over_another_branch_unless_forced() {
    let repository = fixture_repository("test-repo");
    create(&repository, "first");
    repository.git(&["branch", "second", "HEAD^"]);
    let branch = local_branch(&repository, "first");
    for force in [RenameForce::WhenOnlyCaseDiffers, RenameForce::Never] {
        let error = block_on(rename_branch(
            &git(),
            &repository.repository,
            &branch,
            &name("second"),
            force,
        ))
        .unwrap_err();
        assert!(error.is_kind(GitErrorKind::BranchAlreadyExists));
        assert_eq!(names(&repository), ["first", "master", "second"]);
    }

    block_on(rename_branch(
        &git(),
        &repository.repository,
        &branch,
        &name("second"),
        RenameForce::Always,
    ))
    .unwrap();
    assert_eq!(names(&repository), ["master", "second"]);
    assert_eq!(local_branch(&repository, "second").tip, branch.tip);
}

#[test]
fn lists_the_branches_merged_into_a_branch() {
    let repository = fixture_repository("test-repo");
    repository.git(&["branch", "merged", "HEAD^"]);
    repository.git(&["checkout", "-b", "unmerged"]);
    repository.write("unmerged.txt", "pending\n");
    repository.commit_all("unmerged work");
    repository.git(&["checkout", "master"]);

    let merged = block_on(get_merged_branches(
        &git(),
        &repository.repository,
        &name("master"),
    ))
    .unwrap();

    let references: Vec<_> = merged.keys().map(String::as_str).collect();
    assert_eq!(references, ["refs/heads/merged"]);
    assert_eq!(
        merged["refs/heads/merged"].as_str(),
        resolve(&repository, "HEAD^")
    );
}
