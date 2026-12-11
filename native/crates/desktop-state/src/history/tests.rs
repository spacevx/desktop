use desktop_git::ChangesetData;
use desktop_models::{
    AppFileStatus, AppFileStatusDetail, Commit, CommitData, CommitIdentity, CommitSha,
    CommittedFileChange, Diff,
};

use super::{HistoryReload, HistoryState, SelectionChange, is_contiguous};

fn sha(index: usize) -> CommitSha {
    CommitSha::new(&format!("{index:040x}")).unwrap()
}

fn commit(index: usize, parents: &[usize]) -> Commit {
    let identity = CommitIdentity::parse("Mona <mona@example.com> 1475670580 +0000").unwrap();
    Commit::from(CommitData {
        sha: sha(index),
        short_sha: format!("{index:07x}"),
        summary: format!("Commit {index}"),
        body: String::new(),
        author: identity.clone(),
        committer: identity,
        parent_shas: parents.iter().copied().map(sha).collect(),
        trailers: Vec::new(),
        tags: Vec::new(),
    })
}

fn linear(newest: usize, count: usize) -> Vec<Commit> {
    (0..count)
        .map(|offset| newest - offset)
        .map(|index| commit(index, &[index - 1]))
        .collect()
}

fn file(path: &str) -> CommittedFileChange {
    CommittedFileChange {
        path: path.to_owned(),
        status: AppFileStatus::new(AppFileStatusDetail::Modified),
        commitish: sha(1).as_str().to_owned(),
        parent_commitish: format!("{}^", sha(1).as_str()),
    }
}

fn changeset(paths: &[&str]) -> ChangesetData {
    ChangesetData {
        files: paths.iter().map(|path| file(path)).collect(),
        lines_added: 3,
        lines_deleted: 1,
    }
}

fn loaded(commits: Vec<Commit>) -> HistoryState {
    let mut state = HistoryState::default();
    let tip = commits.first().map(|commit| commit.sha.clone());
    state.replace_commits(tip, commits);
    state
}

#[test]
fn recognises_contiguous_rows_in_any_order() {
    assert!(is_contiguous(&[]));
    assert!(is_contiguous(&[4]));
    assert!(is_contiguous(&[4, 3, 2]));
    assert!(is_contiguous(&[2, 4, 3]));
    assert!(!is_contiguous(&[5, 3, 1]));
    assert!(!is_contiguous(&[1, 1]));
}

#[test]
fn selects_the_first_commit_of_a_new_history() {
    let state = loaded(linear(10, 5));
    assert_eq!(state.selection().shas(), [sha(10)]);
    assert_eq!(state.selected_rows(), [0]);
    assert!(state.has_loaded());
    assert!(!state.has_more());
}

#[test]
fn keeps_a_selection_that_is_still_listed_after_a_reload() {
    let mut state = loaded(linear(10, 5));
    assert_eq!(
        state.select_commits(vec![sha(8)], true),
        SelectionChange::Changed
    );
    let change = state.replace_commits(Some(sha(11)), linear(11, 6));
    assert_eq!(change, SelectionChange::Unchanged);
    assert_eq!(state.selected_rows(), [3]);
    let change = state.replace_commits(Some(sha(30)), linear(30, 3));
    assert_eq!(change, SelectionChange::Changed);
    assert_eq!(state.selection().shas(), [sha(30)]);
}

#[test]
fn clears_the_selection_of_an_emptied_history() {
    let mut state = loaded(linear(10, 2));
    assert_eq!(
        state.replace_commits(None, Vec::new()),
        SelectionChange::Changed
    );
    assert_eq!(state.selection().shas().len(), 0);
    assert!(state.commit_at(0).is_none());
}

#[test]
fn reloads_only_when_the_tip_moves_or_nothing_is_listed() {
    let empty = HistoryState::default();
    assert_eq!(empty.reload_for(Some(&sha(1))), HistoryReload::Commits);
    let state = loaded(linear(10, 2));
    assert_eq!(
        state.reload_for(Some(&sha(10))),
        HistoryReload::LocalCommitsOnly
    );
    assert_eq!(state.reload_for(Some(&sha(11))), HistoryReload::Commits);
    assert_eq!(state.reload_for(None), HistoryReload::Commits);
}

#[test]
fn appends_a_batch_only_to_the_history_it_was_loaded_for() {
    let mut state = loaded(linear(200, 100));
    assert!(state.has_more());
    let generation = state.generation();
    assert!(state.append_commits(generation, linear(100, 30)));
    assert_eq!(state.commit_shas().len(), 130);
    assert_eq!(state.row_of(&sha(71)), Some(129));
    assert!(state.has_more());
    assert!(state.append_commits(generation, Vec::new()));
    assert!(!state.has_more());
    state.replace_commits(Some(sha(300)), linear(300, 2));
    assert!(!state.append_commits(generation, linear(298, 2)));
    assert_eq!(state.commit_shas().len(), 2);
}

#[test]
fn orders_a_selection_from_the_oldest_commit() {
    let state = loaded(linear(10, 5));
    let ordered = state.ordered_by_history(&[sha(9), sha(7), sha(8)]);
    assert_eq!(ordered, [sha(7), sha(8), sha(9)]);
}

#[test]
fn a_linear_range_includes_every_selected_commit() {
    let mut state = loaded(linear(10, 5));
    state.select_commits(vec![sha(9), sha(8), sha(7)], true);
    let selection = state.selection();
    assert_eq!(selection.shas_in_diff().len(), 3);
    assert_eq!(selection.unreachable_count(), 0);
    assert!(selection.can_show_diff());
}

#[test]
fn a_range_across_a_merge_leaves_out_the_merged_branch() {
    let commits = vec![
        commit(5, &[4, 3]),
        commit(4, &[2]),
        commit(3, &[2]),
        commit(2, &[1]),
    ];
    let mut state = loaded(commits);
    state.select_commits(vec![sha(4), sha(3), sha(2)], true);
    let selection = state.selection();
    let mut in_diff = selection.shas_in_diff().to_vec();
    in_diff.sort();
    assert_eq!(in_diff, [sha(2), sha(4)]);
    assert_eq!(selection.unreachable_count(), 1);
}

#[test]
fn a_scattered_selection_shows_no_diff() {
    let mut state = loaded(linear(10, 5));
    state.select_commits(vec![sha(10), sha(8)], false);
    assert!(!state.selection().can_show_diff());
    assert_eq!(state.selection().shas_in_diff(), [sha(8), sha(10)]);
}

#[test]
fn selects_the_first_changed_file_and_keeps_a_chosen_one() {
    let mut state = loaded(linear(10, 3));
    let shas = state.selection().shas().to_vec();
    let first = state.apply_changeset(&shas, changeset(&["a.txt", "b.txt"]));
    assert_eq!(first.map(|file| file.path), Some("a.txt".to_owned()));
    assert!(state.select_file(file("b.txt")));
    let kept = state.apply_changeset(&shas, changeset(&["a.txt", "b.txt"]));
    assert_eq!(kept.map(|file| file.path), Some("b.txt".to_owned()));
    assert_eq!(state.selection().changeset().lines_added, 3);
}

#[test]
fn drops_results_for_a_previous_selection() {
    let mut state = loaded(linear(10, 3));
    let previous = state.selection().shas().to_vec();
    state.select_commits(vec![sha(9)], true);
    assert!(
        state
            .apply_changeset(&previous, changeset(&["a.txt"]))
            .is_none()
    );
    assert_eq!(state.selection().changeset().files.len(), 0);
    let current = state.selection().shas().to_vec();
    state.apply_changeset(&current, changeset(&["a.txt"]));
    let id = file("a.txt").id();
    assert!(!state.apply_diff(&previous, &id, Diff::Binary));
    assert!(!state.apply_diff(&current, "other", Diff::Binary));
    assert!(state.apply_diff(&current, &id, Diff::Binary));
    assert!(state.selection().diff().is_some());
}

#[test]
fn tracks_local_commits() {
    let mut state = loaded(linear(10, 3));
    state.set_local_commits(linear(10, 1));
    assert!(state.is_local(&sha(10)));
    assert!(!state.last_commit_is_local());
    let fresh = state.append_local_commits(linear(10, 3));
    assert_eq!(fresh.len(), 2);
    assert!(state.last_commit_is_local());
    assert_eq!(state.local_commit_shas().len(), 3);
}
