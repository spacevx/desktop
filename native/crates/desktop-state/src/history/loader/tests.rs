use std::fmt::Write as _;

use desktop_git::{GitCommand, UntrackedFiles, get_status};
use desktop_models::{CommitSha, Diff};
use futures_lite::future::block_on;

use super::{
    HistoryReload, LocalHistory, NextBatch, load_commit_batch, load_commit_changeset,
    load_commit_file_diff, load_history, load_local_commits, load_next_batch,
};
use crate::{COMMIT_BATCH_SIZE, HistoryState, Tip, test_support::TestRepository};

fn fast_import(test: &TestRepository, count: usize) {
    let mut stream = String::new();
    for index in 1..=count {
        let content = format!("line {index}\n");
        let message = format!("Commit {index}");
        let _ = write!(
            stream,
            "commit refs/heads/main\nauthor Test Author <author@example.com> {time} +0000\ncommitter Test Author <author@example.com> {time} +0000\ndata {}\n{message}\nM 100644 inline log.txt\ndata {}\n{content}\n",
            message.len(),
            content.len(),
            time = 1_600_000_000 + index * 60,
        );
    }
    let command = GitCommand::new("import", test.path())
        .args(["fast-import", "--quiet"])
        .stdin(stream.into_bytes());
    block_on(test.git.run(command)).unwrap();
    test.run(&["reset", "--hard", "main"]);
}

fn tip_of(test: &TestRepository) -> Tip {
    let status = block_on(get_status(&test.git, &test.repository, UntrackedFiles::All)).unwrap();
    Tip::from_status(&status.unwrap())
}

fn head(test: &TestRepository, revision: &str) -> CommitSha {
    let output = test.run(&["rev-parse", revision]);
    CommitSha::new(output.stdout_text().trim()).unwrap()
}

#[test]
fn pages_through_a_long_history() {
    let test = TestRepository::empty();
    fast_import(&test, COMMIT_BATCH_SIZE + 5);
    let tip = tip_of(&test);
    let batch = block_on(load_history(
        &test.git,
        &test.repository,
        &tip,
        HistoryReload::Commits,
    ))
    .unwrap();
    let commits = batch.commits.unwrap();
    assert_eq!(commits.len(), COMMIT_BATCH_SIZE);
    assert_eq!(commits[0].summary, "Commit 105");
    let mut state = HistoryState::default();
    state.replace_commits(batch.tip, commits);
    state.set_local_commits(batch.local_commits);
    assert!(state.has_more());
    let next = block_on(load_next_batch(&test.git, &test.repository, None, 100)).unwrap();
    let NextBatch::Head(rest) = next else {
        panic!("expected the next batch from HEAD");
    };
    assert_eq!(rest.len(), 5);
    assert!(state.append_commits(state.generation(), rest));
    assert_eq!(state.commit_shas().len(), COMMIT_BATCH_SIZE + 5);
    assert_eq!(state.commit_at(104).unwrap().summary, "Commit 1");
    let empty = block_on(load_commit_batch(&test.git, &test.repository, 105)).unwrap();
    assert_eq!(empty.len(), 0);
}

#[test]
fn loads_nothing_for_an_unborn_repository() {
    let test = TestRepository::empty();
    let tip = tip_of(&test);
    assert!(matches!(tip, Tip::Unborn { .. }));
    let batch = block_on(load_history(
        &test.git,
        &test.repository,
        &tip,
        HistoryReload::Commits,
    ))
    .unwrap();
    let mut state = HistoryState::default();
    state.replace_commits(batch.tip, batch.commits.unwrap());
    assert_eq!(state.commit_shas().len(), 0);
    assert_eq!(state.selection().shas().len(), 0);
}

#[test]
fn lists_the_commits_missing_from_the_upstream() {
    let test = TestRepository::empty();
    let origin = TestRepository::empty();
    test.write("a.txt", "a\n");
    test.commit_all("First");
    origin.run(&["config", "receive.denyCurrentBranch", "ignore"]);
    let url = origin.path().to_string_lossy().into_owned();
    test.run(&["remote", "add", "origin", &url]);
    test.run(&["push", "-u", "origin", "main"]);
    test.write("b.txt", "b\n");
    test.commit_all("Second");
    test.write("c.txt", "c\n");
    test.commit_all("Third");
    let tip = tip_of(&test);
    let branch = tip.branch().unwrap();
    let local = block_on(load_local_commits(
        &test.git,
        &test.repository,
        branch,
        None,
    ))
    .unwrap();
    let summaries: Vec<&str> = local.iter().map(|commit| commit.summary.as_str()).collect();
    assert_eq!(summaries, ["Third", "Second"]);
    let known = vec![local[0].sha.clone()];
    let history = LocalHistory {
        branch,
        known: &known,
    };
    let next = block_on(load_next_batch(
        &test.git,
        &test.repository,
        Some(history),
        0,
    ))
    .unwrap();
    assert!(matches!(next, NextBatch::Local(fresh) if fresh.len() == 1));
}

#[test]
fn treats_every_commit_as_local_without_remotes() {
    let test = TestRepository::empty();
    test.write("a.txt", "a\n");
    test.commit_all("First");
    let tip = tip_of(&test);
    let local = block_on(load_local_commits(
        &test.git,
        &test.repository,
        tip.branch().unwrap(),
        None,
    ))
    .unwrap();
    assert_eq!(local.len(), 1);
}

#[test]
fn loads_the_files_and_diff_of_a_commit_and_of_a_range() {
    let test = TestRepository::empty();
    test.write("a.txt", "one\n");
    test.commit_all("First");
    test.write("a.txt", "one\ntwo\n");
    test.write("b.txt", "bee\n");
    test.commit_all("Second");
    test.write("c.txt", "sea\n");
    test.commit_all("Third");
    let second = head(&test, "HEAD~1");
    let third = head(&test, "HEAD");
    let single = block_on(load_commit_changeset(
        &test.git,
        &test.repository,
        std::slice::from_ref(&second),
    ))
    .unwrap();
    let paths: Vec<&str> = single.files.iter().map(|file| file.path.as_str()).collect();
    assert_eq!(paths, ["a.txt", "b.txt"]);
    assert_eq!((single.lines_added, single.lines_deleted), (2, 0));
    let ordered = [second.clone(), third];
    let range = block_on(load_commit_changeset(&test.git, &test.repository, &ordered)).unwrap();
    assert_eq!(range.files.len(), 3);
    let diff = block_on(load_commit_file_diff(
        &test.git,
        &test.repository,
        &single.files[0],
        std::slice::from_ref(&second),
    ))
    .unwrap();
    let Diff::Text(commit_diff) = diff else {
        panic!("expected a text diff");
    };
    assert_eq!(commit_diff.hunks.len(), 1);
    let range_diff = block_on(load_commit_file_diff(
        &test.git,
        &test.repository,
        &range.files[2],
        &ordered,
    ))
    .unwrap();
    assert!(matches!(range_diff, Diff::Text(_)));
}
