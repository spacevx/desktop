use desktop_git::StashEntry;
use desktop_models::{AppFileStatus, AppFileStatusDetail, CommittedFileChange, Diff, TextDiff};

use super::{StashFileRequest, StashFiles, StashState};

fn entry(sha: &str) -> StashEntry {
    StashEntry {
        name: "refs/stash@{0}".to_owned(),
        stash_sha: sha.to_owned(),
        branch_name: "main".to_owned(),
        tree: "tree".to_owned(),
        parents: vec!["parent".to_owned()],
    }
}

fn file(path: &str) -> CommittedFileChange {
    CommittedFileChange {
        path: path.to_owned(),
        status: AppFileStatus::new(AppFileStatusDetail::Modified),
        commitish: "abc".to_owned(),
        parent_commitish: "abc^".to_owned(),
    }
}

fn loaded(paths: &[&str]) -> StashState {
    let mut state = StashState::default();
    assert_eq!(
        state.replace_entry(Some(entry("abc"))),
        Some("abc".to_owned())
    );
    state.apply_files("abc", paths.iter().map(|path| file(path)).collect());
    state
}

fn empty_diff() -> Diff {
    Diff::Text(TextDiff::default())
}

#[test]
fn a_new_entry_starts_loading_its_files_once() {
    let mut state = StashState::default();
    assert_eq!(
        state.replace_entry(Some(entry("abc"))),
        Some("abc".to_owned())
    );
    assert_eq!(state.files(), &StashFiles::Loading);
    assert_eq!(state.replace_entry(Some(entry("abc"))), None);
    assert_eq!(state.replace_entry(None), None);
    assert_eq!(state.entry(), None);
}

#[test]
fn files_of_a_replaced_entry_are_dropped() {
    let mut state = StashState::default();
    state.replace_entry(Some(entry("abc")));
    state.replace_entry(Some(entry("def")));
    assert!(!state.apply_files("abc", vec![file("a")]));
    assert_eq!(state.files(), &StashFiles::Loading);
    state.apply_files("def", vec![file("b")]);
    assert_eq!(state.loaded_files(), [file("b")]);
}

#[test]
fn showing_keeps_the_selected_file_or_picks_the_first() {
    let mut state = loaded(&["a", "b"]);
    state.show(StashFileRequest::KeepCurrent);
    assert_eq!(state.selected_file(), Some(&file("a")));
    let second = file("b").id();
    state.show(StashFileRequest::File(&second));
    assert_eq!(state.selected_file(), Some(&file("b")));
    state.show(StashFileRequest::KeepCurrent);
    assert_eq!(state.selected_file(), Some(&file("b")));
    state.show(StashFileRequest::File("missing"));
    assert_eq!(state.selected_file(), None);
    assert!(state.hide());
    assert!(!state.hide());
}

#[test]
fn files_loaded_while_shown_select_the_first_one() {
    let mut state = StashState::default();
    state.replace_entry(Some(entry("abc")));
    state.show(StashFileRequest::KeepCurrent);
    assert!(state.is_shown());
    assert_eq!(state.selected_file(), None);
    assert!(state.apply_files("abc", vec![file("a"), file("b")]));
    assert_eq!(state.selected_file(), Some(&file("a")));
}

#[test]
fn the_view_follows_the_entry() {
    let mut state = loaded(&["a"]);
    state.show(StashFileRequest::KeepCurrent);
    state.replace_entry(Some(entry("def")));
    assert!(state.is_shown());
    assert_eq!(state.selected_file(), None);
    state.replace_entry(None);
    assert!(!state.is_shown());
}

#[test]
fn a_diff_is_kept_only_for_the_selected_file() {
    let mut state = loaded(&["a", "b"]);
    assert!(!state.apply_diff(&file("a").id(), empty_diff()));
    state.show(StashFileRequest::KeepCurrent);
    assert!(!state.apply_diff(&file("b").id(), empty_diff()));
    assert_eq!(state.diff(), None);
    assert!(state.apply_diff(&file("a").id(), empty_diff()));
    assert!(state.diff().is_some());
}
