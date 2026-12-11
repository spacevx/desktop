use std::collections::BTreeMap;

use desktop_models::{BranchName, CommitSha, Remote};

use super::{
    create_tag, delete_tag, fetch_tags_to_push, get_all_tags, parse_show_ref_tags,
    parse_tags_to_push,
};
use crate::{
    PushOptions, PushTarget, get_commit, push,
    test_support::{
        TestRepository, block_on, fixture_repository, git, local_fork_of, make_commit, remote_named,
    },
};

const NONE: [&str; 0] = [];
const SHA: &str = "7cd6640e5b6ca8dbfd0b33d0281ebe702127079c";
const TAG_OBJECT: &str = "1111111111111111111111111111111111111111";

fn tags_of(repository: &TestRepository, reference: &str) -> Vec<String> {
    block_on(get_commit(&git(), &repository.repository, reference))
        .unwrap()
        .unwrap()
        .tags
}

fn tag(repository: &TestRepository, name: &str, target: &str) {
    block_on(create_tag(&git(), &repository.repository, name, target)).unwrap();
}

#[test]
fn creates_a_tag_with_the_given_name() {
    let repository = fixture_repository("test-repo");
    tag(&repository, "my-new-tag", "HEAD");
    assert_eq!(tags_of(&repository, "HEAD"), ["my-new-tag"]);
}

#[test]
fn creates_a_tag_with_a_comma_in_it() {
    let repository = fixture_repository("test-repo");
    tag(&repository, "my-new-tag,has-a-comma", "HEAD");
    assert_eq!(tags_of(&repository, "HEAD"), ["my-new-tag,has-a-comma"]);
}

#[test]
fn creates_multiple_tags() {
    let repository = fixture_repository("test-repo");
    tag(&repository, "my-new-tag", "HEAD");
    tag(&repository, "another-tag", "HEAD");
    let mut tags = tags_of(&repository, "HEAD");
    tags.sort();
    assert_eq!(tags, ["another-tag", "my-new-tag"]);
}

#[test]
fn creates_a_tag_on_a_specified_commit() {
    let repository = fixture_repository("test-repo");
    let parent = repository.rev_parse("HEAD~1");
    tag(&repository, "my-new-tag", &parent);
    assert_eq!(tags_of(&repository, &parent), ["my-new-tag"]);
    assert_eq!(tags_of(&repository, "HEAD"), NONE);
}

#[test]
fn fails_when_the_tag_already_exists() {
    let repository = fixture_repository("test-repo");
    tag(&repository, "my-new-tag", "HEAD");
    let error = block_on(create_tag(
        &git(),
        &repository.repository,
        "my-new-tag",
        "HEAD",
    ))
    .unwrap_err();
    assert!(error.to_string().to_lowercase().contains("already exists"));
}

#[test]
fn deletes_a_tag_with_the_given_name() {
    let repository = fixture_repository("test-repo");
    tag(&repository, "my-new-tag", "HEAD");
    block_on(delete_tag(&git(), &repository.repository, "my-new-tag")).unwrap();
    assert_eq!(tags_of(&repository, "HEAD"), NONE);
}

#[test]
fn lists_no_tags_in_a_repository_without_tags() {
    let repository = fixture_repository("test-repo");
    assert_eq!(
        block_on(get_all_tags(&git(), &repository.repository)).unwrap(),
        BTreeMap::new()
    );
}

#[test]
fn lists_every_created_tag_with_its_commit() {
    let repository = fixture_repository("test-repo");
    let head = repository.rev_parse("HEAD");
    tag(&repository, "my-new-tag", &head);
    tag(&repository, "another-tag", &head);
    let tags = block_on(get_all_tags(&git(), &repository.repository)).unwrap();
    let listed: Vec<(&str, &str)> = tags
        .iter()
        .map(|(name, sha)| (name.as_str(), sha.as_str()))
        .collect();
    assert_eq!(
        listed,
        [
            ("another-tag", head.as_str()),
            ("my-new-tag", head.as_str())
        ]
    );
}

#[test]
fn keeps_the_peeled_commit_of_an_annotated_tag() {
    let output = format!("{TAG_OBJECT} refs/tags/v1\n{SHA} refs/tags/v1^{{}}\n");
    let tags = parse_show_ref_tags(&output);
    assert_eq!(tags.get("v1").map(CommitSha::as_str), Some(SHA));
}

#[test]
fn reads_only_new_tags_from_the_porcelain_output() {
    let output = "To ../origin\n=\trefs/heads/master:refs/heads/master\t[up to date]\n*\trefs/tags/v1:refs/tags/v1\t[new tag]\n*\trefs/heads/x:refs/heads/x\t[new branch]\nDone\n*\trefs/tags/late:refs/tags/late\t[new tag]\n";
    assert_eq!(parse_tags_to_push(output), ["v1"]);
}

fn tagged_fork() -> (TestRepository, TestRepository, Remote) {
    let upstream = fixture_repository("test-repo-with-tags");
    let fork = local_fork_of(&upstream);
    let remote = remote_named("origin", &upstream.path_text());
    (fork, upstream, remote)
}

fn tags_to_push(fork: &TestRepository, remote: &Remote) -> Vec<String> {
    block_on(fetch_tags_to_push(
        &git(),
        &fork.repository,
        remote,
        "master",
    ))
    .unwrap()
}

#[test]
fn finds_no_tags_to_push_without_new_tags() {
    let (fork, _upstream, remote) = tagged_fork();
    assert_eq!(tags_to_push(&fork, &remote), NONE);
}

#[test]
fn finds_local_tags_that_have_not_been_pushed() {
    let (fork, _upstream, remote) = tagged_fork();
    tag(&fork, "my-new-tag", "HEAD");
    assert_eq!(tags_to_push(&fork, &remote), ["my-new-tag"]);
}

#[test]
fn finds_no_tags_to_push_after_pushing_the_tag() {
    let (fork, _upstream, remote) = tagged_fork();
    tag(&fork, "my-new-tag", "HEAD");
    let master = BranchName::new("master").unwrap();
    let tags = ["my-new-tag".to_owned()];
    let target = PushTarget {
        remote: &remote,
        local_branch: &master,
        remote_branch: None,
        tags: &tags,
    };
    let options = PushOptions::default();
    block_on(push(&git(), &fork.repository, &target, &options, None)).unwrap();
    assert_eq!(tags_to_push(&fork, &remote), NONE);
}

#[test]
fn ignores_tags_on_branches_that_are_not_pushed() {
    let (fork, _upstream, remote) = tagged_fork();
    fork.git(&["checkout", "-b", "new-branch"]);
    make_commit(&fork, &[("README.md", "Hi world\n")], "a commit");
    tag(&fork, "my-new-tag", "HEAD");
    assert_eq!(tags_to_push(&fork, &remote), NONE);
}

#[test]
fn finds_tags_to_push_even_when_the_branch_cannot_be_pushed() {
    let (fork, upstream, remote) = tagged_fork();
    make_commit(&upstream, &[("README.md", "Hi world\n")], "a commit");
    tag(&fork, "my-new-tag", "HEAD");
    assert_eq!(tags_to_push(&fork, &remote), ["my-new-tag"]);
}
