use std::{collections::HashMap, fs, path::Path, sync::Arc};

use desktop_git::{NoRenameIndexStatus, WhitespaceChanges, get_working_directory_diff};
use desktop_models::{
    AppFileStatus, AppFileStatusDetail, DiffSelection, InitialSelection, WorkingDirectoryFileChange,
};
use desktop_win::recycle_bin::RecycleBinError;
use futures_lite::future::block_on;

use super::{
    ConfirmationSetting, DiscardMode, DiscardOutcome, DiscardPaths, DiscardRequest, DiscardScope,
    DiscardSelectionRequest, MAXIMUM_LISTED_DISCARD_FILES, RecycleFailure, absolute_path,
    discard_changes, discard_paths, discard_selection, necessary_paths,
};
use crate::test_support::TestRepository;

fn change(path: &str, detail: AppFileStatusDetail) -> WorkingDirectoryFileChange {
    WorkingDirectoryFileChange::new(
        path.to_owned(),
        AppFileStatus::new(detail),
        DiffSelection::from_initial_selection(InitialSelection::All),
    )
}

fn status(test: &TestRepository) -> String {
    test.run(&["status", "--porcelain", "--untracked-files=all"])
        .stdout_text()
        .into_owned()
}

fn deleting_recycler(path: &Path) -> Result<(), RecycleBinError> {
    fs::remove_file(path).map_err(|_| RecycleBinError::NotRecyclable)
}

fn failing_recycler(_path: &Path) -> Result<(), RecycleBinError> {
    Err(RecycleBinError::NotRecyclable)
}

fn committed() -> TestRepository {
    let test = TestRepository::empty();
    test.write("tracked.txt", "one\ntwo\n");
    test.write("old.txt", "old\n");
    test.commit_all("initial");
    test
}

fn discard(
    test: &TestRepository,
    files: &[WorkingDirectoryFileChange],
    mode: DiscardMode,
    recycler: super::Recycler,
) -> DiscardOutcome {
    block_on(discard_changes(
        &test.git,
        &test.repository,
        files,
        mode,
        recycler,
    ))
    .unwrap()
}

#[test]
fn lists_both_paths_of_renamed_and_copied_files() {
    let renamed = change(
        "new.txt",
        AppFileStatusDetail::Renamed {
            old_path: "old.txt".to_owned(),
            includes_modifications: false,
        },
    );
    let paths = discard_paths(&[renamed, change("a.txt", AppFileStatusDetail::Modified)]);
    assert_eq!(paths.checkout, ["old.txt", "a.txt"]);
    assert_eq!(paths.reset, ["new.txt", "old.txt", "a.txt"]);
}

#[test]
fn resets_only_paths_changed_in_the_index_and_skips_new_submodules() {
    let paths = DiscardPaths {
        checkout: vec!["a".to_owned(), "module".to_owned(), "added".to_owned()],
        reset: vec!["a".to_owned(), "module".to_owned(), "added".to_owned()],
    };
    let submodules = ["module".to_owned(), "added".to_owned()];
    let index = HashMap::from([
        ("a".to_owned(), NoRenameIndexStatus::Modified),
        ("added".to_owned(), NoRenameIndexStatus::Added),
    ]);
    let necessary = necessary_paths(&paths, &submodules, &index);
    assert_eq!(necessary.submodules, ["module", "added"]);
    assert_eq!(necessary.reset, ["a", "added"]);
    assert_eq!(necessary.checkout, ["a", "module"]);
}

#[test]
fn builds_windows_paths_from_git_paths() {
    let path = absolute_path(Path::new("C:\\repository"), "src/lib.rs");
    assert_eq!(path, Path::new("C:\\repository\\src\\lib.rs"));
}

#[test]
fn discards_modified_untracked_and_staged_files() {
    let test = committed();
    test.write("tracked.txt", "changed\n");
    test.write("untracked.txt", "new\n");
    test.write("staged.txt", "staged\n");
    test.run(&["add", "staged.txt"]);
    fs::remove_file(test.path().join("old.txt")).unwrap();
    let files = [
        change("tracked.txt", AppFileStatusDetail::Modified),
        change("untracked.txt", AppFileStatusDetail::Untracked),
        change("staged.txt", AppFileStatusDetail::New),
        change("old.txt", AppFileStatusDetail::Deleted),
    ];

    let mode = DiscardMode::MoveToRecycleBin(RecycleFailure::Ask);
    let outcome = discard(&test, &files, mode, deleting_recycler);

    assert_eq!(outcome, DiscardOutcome::Discarded);
    assert_eq!(status(&test), "");
    assert!(test.path().join("old.txt").exists());
}

#[test]
fn discards_a_staged_rename() {
    let test = committed();
    test.run(&["mv", "old.txt", "new.txt"]);
    let renamed = change(
        "new.txt",
        AppFileStatusDetail::Renamed {
            old_path: "old.txt".to_owned(),
            includes_modifications: false,
        },
    );

    let mode = DiscardMode::MoveToRecycleBin(RecycleFailure::Ask);
    discard(&test, &[renamed], mode, deleting_recycler);

    assert_eq!(status(&test), "");
    assert!(!test.path().join("new.txt").exists());
}

#[test]
fn stops_and_asks_when_the_recycle_bin_refuses_a_file() {
    let test = committed();
    test.write("tracked.txt", "changed\n");
    test.write("untracked.txt", "new\n");
    let files = [
        change("tracked.txt", AppFileStatusDetail::Modified),
        change("untracked.txt", AppFileStatusDetail::Untracked),
    ];

    let mode = DiscardMode::MoveToRecycleBin(RecycleFailure::Ask);
    let outcome = discard(&test, &files, mode, failing_recycler);

    assert_eq!(outcome, DiscardOutcome::NeedsPermanentDeletion);
    assert_eq!(status(&test), " M tracked.txt\n?? untracked.txt\n");
}

#[test]
fn deletes_permanently_when_asked_to() {
    let test = committed();
    test.write("tracked.txt", "changed\n");
    test.write("untracked.txt", "new\n");
    let files = [
        change("tracked.txt", AppFileStatusDetail::Modified),
        change("untracked.txt", AppFileStatusDetail::Untracked),
    ];

    let mode = DiscardMode::MoveToRecycleBin(RecycleFailure::DeletePermanently);
    discard(&test, &files, mode, failing_recycler);
    assert_eq!(status(&test), "");

    test.write("untracked.txt", "again\n");
    let untracked = [change("untracked.txt", AppFileStatusDetail::Untracked)];
    discard(
        &test,
        &untracked,
        DiscardMode::DeletePermanently,
        failing_recycler,
    );
    assert_eq!(status(&test), "");
}

#[test]
fn discards_the_selected_lines_only() {
    let test = committed();
    test.write("tracked.txt", "one\ntwo\nthree\nfour\n");
    let file = change("tracked.txt", AppFileStatusDetail::Modified);
    let diff = block_on(get_working_directory_diff(
        &test.git,
        &test.repository,
        &file,
        WhitespaceChanges::Shown,
    ))
    .unwrap();
    let text_diff = diff.as_text().unwrap().clone();
    let added: Vec<usize> = text_diff
        .hunks
        .iter()
        .flat_map(|hunk| {
            hunk.lines
                .iter()
                .enumerate()
                .filter(|(_, line)| line.is_includeable_line())
                .map(|(index, _)| hunk.unified_diff_start + index)
        })
        .collect();
    let selection = DiffSelection::from_initial_selection(InitialSelection::None)
        .with_line_selection(*added.first().unwrap(), true);
    let request = DiscardSelectionRequest {
        file,
        diff: Arc::new(text_diff),
        selection,
    };

    block_on(discard_selection(&test.git, &test.repository, &request)).unwrap();

    let contents = fs::read_to_string(test.path().join("tracked.txt")).unwrap();
    assert_eq!(contents.replace("\r\n", "\n"), "one\ntwo\nfour\n");
}

#[test]
fn lists_the_files_only_when_there_are_few_of_them() {
    let file = |index: usize| change(&format!("file-{index}"), AppFileStatusDetail::Modified);
    let request = |count: usize| DiscardRequest {
        files: (0..count).map(file).collect(),
        scope: DiscardScope::Selected,
        setting: ConfirmationSetting::Hidden,
    };
    assert_eq!(
        request(MAXIMUM_LISTED_DISCARD_FILES)
            .listed_files()
            .map(<[_]>::len),
        Some(MAXIMUM_LISTED_DISCARD_FILES)
    );
    assert_eq!(
        request(MAXIMUM_LISTED_DISCARD_FILES + 1).listed_files(),
        None
    );
}
