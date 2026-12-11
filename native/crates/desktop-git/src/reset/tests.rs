use std::fs;

use super::{GitResetMode, reset, reset_paths, unstage_all};
use crate::test_support::{block_on, empty_repository, fixture_repository, git};

#[test]
fn can_hard_reset_a_repository() {
    let repository = fixture_repository("test-repo");
    repository.write("README.md", "Hi world\n");
    assert_eq!(repository.status_entries(), [" M README.md"]);

    block_on(reset(
        &git(),
        &repository.repository,
        GitResetMode::Hard,
        "HEAD",
    ))
    .unwrap();

    assert_eq!(repository.status_entries().len(), 0);
}

#[test]
fn soft_and_mixed_resets_move_the_branch_and_keep_the_working_directory() {
    let repository = empty_repository();
    repository.make_commit(&[("file.txt", Some("first\n"))], "first");
    let first = repository.head();
    repository.make_commit(&[("file.txt", Some("second\n"))], "second");
    let second = repository.head();

    block_on(reset(
        &git(),
        &repository.repository,
        GitResetMode::Soft,
        &first,
    ))
    .unwrap();
    assert_eq!(repository.head(), first);
    assert_eq!(repository.status_entries(), ["M  file.txt"]);

    block_on(reset(
        &git(),
        &repository.repository,
        GitResetMode::Soft,
        &second,
    ))
    .unwrap();
    block_on(reset(
        &git(),
        &repository.repository,
        GitResetMode::Mixed,
        &first,
    ))
    .unwrap();
    assert_eq!(repository.head(), first);
    assert_eq!(repository.status_entries(), [" M file.txt"]);
}

#[test]
fn unstages_only_the_requested_files_with_windows_compatible_names() {
    let repository = empty_repository();
    let selected_paths = ["selected file.txt", "-selected.txt"];
    let paths = ["selected file.txt", "-selected.txt", "unrelated.txt"];
    for path in paths {
        repository.write(path, "original\n");
    }
    repository.git(&["add", "--all"]);
    repository.git(&["commit", "-m", "Initial files"]);
    for path in paths {
        repository.write(path, "modified\n");
    }
    repository.git(&["add", "--all"]);

    block_on(reset_paths(
        &git(),
        &repository.repository,
        GitResetMode::Mixed,
        "HEAD",
        &selected_paths,
    ))
    .unwrap();

    let remaining = repository.git(&["diff", "--cached", "--name-only", "-z"]);
    let remaining = remaining.stdout_text();
    let staged: Vec<&str> = remaining
        .split('\0')
        .filter(|path| !path.is_empty())
        .collect();
    assert_eq!(staged, ["unrelated.txt"]);
    for path in paths {
        let index = repository.git(&["show", &format!(":{path}")]);
        let expected = if selected_paths.contains(&path) {
            "original\n"
        } else {
            "modified\n"
        };
        assert_eq!(index.stdout_text(), expected);
        assert_eq!(
            fs::read_to_string(repository.path().join(path)).unwrap(),
            "modified\n"
        );
    }
}

#[test]
fn does_nothing_without_paths() {
    let repository = empty_repository();
    repository.make_commit(&[("file.txt", Some("first\n"))], "first");
    repository.write("file.txt", "second\n");
    repository.git(&["add", "--all"]);

    block_on(reset_paths(
        &git(),
        &repository.repository,
        GitResetMode::Mixed,
        "HEAD",
        &[],
    ))
    .unwrap();

    assert_eq!(repository.status_entries(), ["M  file.txt"]);
}

#[test]
fn unstages_every_path() {
    let repository = empty_repository();
    repository.make_commit(&[("file.txt", Some("first\n"))], "first");
    repository.write("file.txt", "second\n");
    repository.write("new.txt", "new\n");
    repository.git(&["add", "--all"]);

    block_on(unstage_all(&git(), &repository.repository)).unwrap();

    assert_eq!(repository.status_entries(), [" M file.txt", "?? new.txt"]);
}
