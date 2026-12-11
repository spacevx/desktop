use std::sync::{Arc, Mutex};

use desktop_models::{Commit, CommitOneLine, CommitSha};

use super::{SquashRequest, squash, squash_todo};
use crate::{
    InteractiveRebaseResult, LogOptions, get_commits,
    test_support::{TestRepository, block_on, empty_repository, git},
};

fn one_line(sha: &str, summary: &str) -> CommitOneLine {
    CommitOneLine {
        sha: CommitSha::new(sha).unwrap(),
        summary: summary.to_owned(),
    }
}

fn sha(character: char) -> String {
    std::iter::repeat_n(character, 40).collect()
}

fn history() -> Vec<CommitOneLine> {
    ["e", "d", "c", "b", "a"]
        .iter()
        .map(|name| one_line(&sha(name.chars().next().unwrap()), name))
        .collect()
}

fn id(name: char) -> CommitSha {
    CommitSha::new(&sha(name)).unwrap()
}

fn actions(todo: &str) -> Vec<String> {
    todo.lines()
        .map(|line| {
            let mut parts = line.split(' ');
            let action = parts.next().unwrap();
            parts.next();
            format!("{action} {}", parts.next().unwrap())
        })
        .collect()
}

#[test]
fn replays_the_squashed_commits_at_the_target_in_log_order() {
    let todo = squash_todo(&history(), &[id('a'), id('e')], &id('c')).unwrap();
    assert_eq!(
        actions(&todo),
        ["pick b", "pick a", "squash c", "squash e", "pick d"]
    );
}

#[test]
fn squashes_the_newer_commit_onto_the_older_one() {
    let todo = squash_todo(&history(), &[id('d')], &id('e')).unwrap();
    assert_eq!(
        actions(&todo),
        ["pick a", "pick b", "pick c", "pick d", "squash e"]
    );
}

#[test]
fn refuses_invalid_requests() {
    assert!(squash_todo(&history(), &[], &id('c')).is_err());
    assert!(squash_todo(&history(), &[id('c')], &id('c')).is_err());
    assert!(squash_todo(&[], &[id('a')], &id('c')).is_err());
    assert!(squash_todo(&history(), &[id('a')], &id('f')).is_err());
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

fn log(repository: &TestRepository) -> Vec<Commit> {
    block_on(get_commits(
        &git(),
        &repository.repository,
        LogOptions::default(),
    ))
    .unwrap()
}

#[test]
fn squashes_two_commits_with_the_given_message() {
    let repository = repository_with_commits(3);
    let commits = log(&repository);
    let request = SquashRequest {
        to_squash: &commits[0..1],
        squash_onto: &commits[1],
        last_retained_commit_ref: Some(commits[2].sha.as_str()),
        commit_message: "Squashed\n\nBoth commits".to_owned(),
    };
    let updates = Arc::new(Mutex::new(Vec::new()));
    let recorded = Arc::clone(&updates);
    let progress = Box::new(move |update| recorded.lock().unwrap().push(update));
    let result = block_on(squash(
        &git(),
        &repository.repository,
        request,
        Some(progress),
    ))
    .unwrap();
    assert_eq!(result, InteractiveRebaseResult::CompletedWithoutError);
    let after = log(&repository);
    assert_eq!(after.len(), 2);
    assert_eq!(after[0].summary, "Squashed");
    assert_eq!(after[0].body.trim(), "Both commits");
    assert!(!updates.lock().unwrap().is_empty());
    assert_eq!(repository.status_entries().len(), 0);
}

#[test]
fn squashes_onto_the_root_commit() {
    let repository = repository_with_commits(2);
    let commits = log(&repository);
    let request = SquashRequest {
        to_squash: &commits[0..1],
        squash_onto: &commits[1],
        last_retained_commit_ref: None,
        commit_message: "Root".to_owned(),
    };
    let result = block_on(squash(&git(), &repository.repository, request, None)).unwrap();
    assert_eq!(result, InteractiveRebaseResult::CompletedWithoutError);
    let after = log(&repository);
    assert_eq!(after.len(), 1);
    assert_eq!(after[0].summary, "Root");
}

#[test]
fn stops_on_conflicts() {
    let repository = empty_repository();
    repository.make_commit(&[("file.md", Some("one\n"))], "First");
    repository.make_commit(&[("file.md", Some("two\n"))], "Second");
    repository.make_commit(&[("other.md", Some("other\n"))], "Third");
    repository.make_commit(&[("file.md", Some("three\n"))], "Fourth");
    let commits = log(&repository);
    let request = SquashRequest {
        to_squash: &commits[0..1],
        squash_onto: &commits[3],
        last_retained_commit_ref: None,
        commit_message: "Conflicted".to_owned(),
    };
    let result = block_on(squash(&git(), &repository.repository, request, None)).unwrap();
    assert_eq!(result, InteractiveRebaseResult::ConflictsEncountered);
    assert!(repository.path().join(".git").join("REBASE_HEAD").exists());
}
