use desktop_models::{Commit, CommitOneLine, CommitSha};

use super::{ReorderRequest, reorder, reorder_todo};
use crate::{
    InteractiveRebaseResult, LogOptions, get_commits,
    test_support::{TestRepository, block_on, empty_repository, git},
};

fn sha(character: char) -> String {
    std::iter::repeat_n(character, 40).collect()
}

fn id(name: char) -> CommitSha {
    CommitSha::new(&sha(name)).unwrap()
}

fn history() -> Vec<CommitOneLine> {
    ['e', 'd', 'c', 'b', 'a']
        .iter()
        .map(|name| CommitOneLine {
            sha: id(*name),
            summary: name.to_string(),
        })
        .collect()
}

fn summaries(todo: &str) -> Vec<String> {
    todo.lines()
        .map(|line| line.rsplit(' ').next().unwrap().to_owned())
        .collect()
}

#[test]
fn moves_commits_before_the_base_commit_in_log_order() {
    let todo = reorder_todo(&history(), &[id('a'), id('e')], Some(&id('c'))).unwrap();
    assert_eq!(summaries(&todo), ["b", "a", "e", "c", "d"]);
    assert!(todo.lines().all(|line| line.starts_with("pick ")));
}

#[test]
fn moves_commits_to_the_top_without_a_base_commit() {
    let todo = reorder_todo(&history(), &[id('b')], None).unwrap();
    assert_eq!(summaries(&todo), ["a", "c", "d", "e", "b"]);
}

#[test]
fn refuses_invalid_requests() {
    assert!(reorder_todo(&history(), &[], None).is_err());
    assert!(reorder_todo(&[], &[id('a')], None).is_err());
    assert!(reorder_todo(&history(), &[id('a')], Some(&id('f'))).is_err());
}

fn repository_with_commits(count: usize) -> TestRepository {
    let repository = empty_repository();
    for index in 1..=count {
        let name = format!("file{index}.md");
        let contents = format!("content {index}");
        repository.make_commit(
            &[(name.as_str(), Some(contents.as_str()))],
            &format!("Commit {index}"),
        );
    }
    repository
}

fn summaries_of(repository: &TestRepository) -> Vec<String> {
    let commits: Vec<Commit> = block_on(get_commits(
        &git(),
        &repository.repository,
        LogOptions::default(),
    ))
    .unwrap();
    commits.into_iter().map(|commit| commit.summary).collect()
}

fn log(repository: &TestRepository) -> Vec<Commit> {
    block_on(get_commits(
        &git(),
        &repository.repository,
        LogOptions::default(),
    ))
    .unwrap()
}

#[test]
fn moves_the_newest_commit_below_an_older_one() {
    let repository = repository_with_commits(3);
    let commits = log(&repository);
    let request = ReorderRequest {
        to_move: &commits[0..1],
        before_commit: Some(&commits[1]),
        last_retained_commit_ref: Some(commits[2].sha.as_str()),
    };
    let result = block_on(reorder(&git(), &repository.repository, request, None)).unwrap();
    assert_eq!(result, InteractiveRebaseResult::CompletedWithoutError);
    assert_eq!(
        summaries_of(&repository),
        ["Commit 2", "Commit 3", "Commit 1"]
    );
}

#[test]
fn moves_the_root_commit_to_the_top() {
    let repository = repository_with_commits(3);
    let commits = log(&repository);
    let request = ReorderRequest {
        to_move: &commits[2..3],
        before_commit: None,
        last_retained_commit_ref: None,
    };
    let result = block_on(reorder(&git(), &repository.repository, request, None)).unwrap();
    assert_eq!(result, InteractiveRebaseResult::CompletedWithoutError);
    assert_eq!(
        summaries_of(&repository),
        ["Commit 1", "Commit 3", "Commit 2"]
    );
}
