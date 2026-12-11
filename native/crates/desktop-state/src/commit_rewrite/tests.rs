use std::sync::Arc;

use desktop_models::{Commit, CommitIdentity, CommitSha, GitAuthor};

use super::{
    InsertionSide, KeyboardInsertion, KeyboardMotion, RewriteBanner, RewriteKind,
    SquashMessageRequest, UndoPoint, auto_scroll_delta, insertion_row, last_retained_commit_ref,
    reorder_drop, squash_drop, squashed_commit_description, unique_co_authors,
};

fn sha(index: usize) -> CommitSha {
    CommitSha::new(&format!("{index:040x}")).unwrap()
}

fn commit(index: usize, summary: &str, body: &str) -> Arc<Commit> {
    let identity = CommitIdentity::parse("Joe <joe@example.com> 1700000000 +0000").unwrap();
    Arc::new(Commit {
        sha: sha(index),
        short_sha: format!("{index:07x}"),
        summary: summary.to_owned(),
        body: body.to_owned(),
        author: identity.clone(),
        committer: identity,
        parent_shas: Vec::new(),
        trailers: Vec::new(),
        tags: Vec::new(),
        co_authors: Vec::new(),
        body_without_co_authors: body.to_owned(),
        is_authored_by_committer: true,
    })
}

fn shas(count: usize) -> Vec<CommitSha> {
    (0..count).map(sha).collect()
}

#[test]
fn describes_the_squashed_commits_after_the_target_body() {
    let onto = commit(2, "Target", "Target body");
    let squashed = [commit(0, "First ", " First body "), commit(1, "Second", "")];
    assert_eq!(
        squashed_commit_description(&squashed, &onto),
        "Target body\n\nFirst\n\nFirst body\n\nSecond\n\n"
    );
    assert_eq!(squashed_commit_description(&[], &commit(3, "x", "")), "");
}

#[test]
fn keeps_each_co_author_once() {
    let author = GitAuthor {
        name: "Ann".to_owned(),
        email: "ann@example.com".to_owned(),
    };
    let mut first = Commit::clone(&commit(0, "a", ""));
    first.co_authors = vec![author.clone()];
    let mut second = Commit::clone(&commit(1, "b", ""));
    second.co_authors = vec![author.clone()];
    let authors = unique_co_authors(&[Arc::new(first), Arc::new(second)]);
    assert_eq!(authors, [author]);
}

#[test]
fn prepares_the_squash_message_without_the_target_among_squashed_commits() {
    let onto = commit(1, "Target", "");
    let request = SquashMessageRequest::new(
        &[commit(0, "Newer", ""), Arc::clone(&onto)],
        Arc::clone(&onto),
        None,
    );
    assert_eq!(request.to_squash.len(), 1);
    assert_eq!(request.summary, "Target");
    assert_eq!(request.title(), "Squash 2 Commits");
    assert!(!SquashMessageRequest::can_submit("  "));
    let context = request.commit_context("Joined", "");
    assert_eq!(context.description, None);
    assert_eq!(context.trailers.len(), 0);
}

#[test]
fn retains_the_parent_of_the_oldest_involved_commit() {
    let list = shas(5);
    assert_eq!(
        last_retained_commit_ref(&[0, 2], &list, false),
        Some(format!("{}^", sha(2)))
    );
    assert_eq!(last_retained_commit_ref(&[4, 1], &list, false), None);
    assert_eq!(
        last_retained_commit_ref(&[4], &list, true),
        Some(format!("{}^", sha(4)))
    );
    assert_eq!(last_retained_commit_ref(&[], &list, false), None);
}

#[test]
fn ignores_drops_that_keep_the_order() {
    let list = shas(5);
    let dragged = [commit(1, "b", ""), commit(2, "c", "")];
    assert_eq!(reorder_drop(1, &dragged, &list, false), None);
    assert_eq!(reorder_drop(2, &dragged, &list, false), None);
    assert_eq!(reorder_drop(3, &dragged, &list, false), None);
    let top = [commit(0, "a", "")];
    assert_eq!(reorder_drop(0, &top, &list, false), None);
}

#[test]
fn moves_the_dragged_commits_below_the_row_above_the_insertion() {
    let list = shas(5);
    let dragged = [commit(0, "a", "")];
    let drop = reorder_drop(3, &dragged, &list, false).unwrap();
    assert_eq!(drop.before_row, Some(2));
    assert_eq!(drop.last_retained_commit_ref, Some(format!("{}^", sha(2))));
    let to_top = reorder_drop(0, &[commit(3, "d", "")], &list, false).unwrap();
    assert_eq!(to_top.before_row, None);
    let to_bottom = reorder_drop(5, &dragged, &list, false).unwrap();
    assert_eq!(to_bottom.before_row, Some(4));
    assert_eq!(to_bottom.last_retained_commit_ref, None);
}

#[test]
fn squashes_only_onto_another_commit() {
    let list = shas(4);
    assert_eq!(squash_drop(1, &[commit(1, "b", "")], &list, false), None);
    assert_eq!(
        squash_drop(2, &[commit(0, "a", "")], &list, false),
        Some(Some(format!("{}^", sha(2))))
    );
    assert_eq!(squash_drop(9, &[commit(0, "a", "")], &list, false), None);
}

#[test]
fn moves_the_keyboard_insertion_point() {
    let list = shas(3);
    let mut insertion = KeyboardInsertion::new(vec![commit(1, "b", "")], &list, &[1]);
    assert_eq!(insertion.insertion, 1);
    assert!(insertion.is_selected(1));
    assert_eq!(insertion.side_for(1), Some(InsertionSide::Above));
    assert_eq!(insertion.side_for(0), Some(InsertionSide::Below));
    assert_eq!(insertion.side_for(2), None);
    assert!(insertion.move_insertion(KeyboardMotion::End, 3));
    assert_eq!(insertion.insertion, 3);
    assert_eq!(insertion.side_for(2), Some(InsertionSide::Below));
    assert!(!insertion.move_insertion(KeyboardMotion::Down, 3));
    assert_eq!(
        insertion.announcement(3),
        "Press Enter to insert the selected commit after commit 3 or Escape to cancel."
    );
    insertion.move_insertion(KeyboardMotion::Home, 3);
    assert!(!insertion.move_insertion(KeyboardMotion::Up, 3));
    assert_eq!(insertion_row(2, InsertionSide::Below), 3);
}

#[test]
fn words_the_banners_like_desktop() {
    let undo = UndoPoint {
        kind: RewriteKind::Squash,
        sha: sha(0),
        branch_name: "main".to_owned(),
        count: 3,
    };
    assert_eq!(
        RewriteBanner::Successful(undo).message(),
        "Successfully squashed 3 commits."
    );
    let undone = RewriteBanner::Undone {
        kind: RewriteKind::Reorder,
        count: 1,
    };
    assert_eq!(undone.message(), "Reorder of 1 commit undone.");
    assert_eq!(undone.undo(), None);
}

#[test]
fn scrolls_faster_closer_to_the_edges() {
    assert_eq!(auto_scroll_delta(100.0, 15.0, 30.0, 5.0), Some(10.0));
    assert_eq!(auto_scroll_delta(10.0, 100.0, 30.0, 5.0), Some(-15.0));
    assert_eq!(auto_scroll_delta(50.0, 50.0, 30.0, 5.0), None);
    assert_eq!(auto_scroll_delta(-5.0, 300.0, 30.0, 5.0), None);
}
