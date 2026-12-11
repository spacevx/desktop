use std::path::PathBuf;

use desktop_storage::Database;
use futures_lite::future::block_on;

use super::{
    AddedRepositories, add_repositories, last_selected_repository_id, load_repositories,
    match_existing_repository, remember_selected_repository, remove_repository,
};
use crate::{Storage, test_support::TestRepository};

fn storage() -> Storage {
    Storage::new(Database::open_in_memory().unwrap())
}

fn add(test: &TestRepository, storage: &Storage, path: PathBuf) -> AddedRepositories {
    block_on(add_repositories(&test.git, storage, &[path])).unwrap()
}

#[test]
fn adds_a_repository_at_its_top_level_directory() {
    let test = TestRepository::empty();
    test.write("nested/file.txt", "contents\n");
    let storage = storage();

    let added = add(&test, &storage, test.path().join("nested"));

    assert_eq!(added.invalid_paths.len(), 0);
    let [repository] = added.repositories.as_slice() else {
        panic!("expected one repository");
    };
    assert_eq!(repository.path.as_path(), test.path());
    assert!(!repository.is_missing);
    assert_eq!(load_repositories(&storage).unwrap().len(), 1);
}

#[test]
fn returns_the_existing_repository_when_added_twice() {
    let test = TestRepository::empty();
    let storage = storage();

    let first = add(&test, &storage, test.path().to_path_buf());
    let upper = PathBuf::from(test.path().to_string_lossy().to_uppercase());
    let second = add(&test, &storage, upper);

    assert_eq!(first.repositories, second.repositories);
    assert_eq!(load_repositories(&storage).unwrap().len(), 1);
}

#[test]
fn reports_paths_that_are_not_repositories() {
    let test = TestRepository::empty();
    let storage = storage();
    let outside = tempfile::tempdir().unwrap();

    let added = add(&test, &storage, outside.path().to_path_buf());

    assert_eq!(added.repositories.len(), 0);
    assert_eq!(
        added.invalid_paths_message().unwrap(),
        format!("{} isn't a Git repository.", outside.path().display())
    );
    assert_eq!(load_repositories(&storage).unwrap().len(), 0);
}

#[test]
fn lists_at_most_three_invalid_paths() {
    let added = AddedRepositories {
        repositories: Vec::new(),
        invalid_paths: ["a", "b", "c", "d", "e"].map(PathBuf::from).to_vec(),
    };
    assert_eq!(
        added.invalid_paths_message().unwrap(),
        "The following paths aren't Git repositories:\n\n- a\n- b\n- c\n\n(and 2 more)"
    );
    assert_eq!(AddedRepositories::default().invalid_paths_message(), None);
}

#[test]
fn matches_paths_without_regard_to_case_or_separator() {
    let test = TestRepository::empty();
    let storage = storage();
    let added = add(&test, &storage, test.path().to_path_buf());
    let with_slashes = test
        .path()
        .to_string_lossy()
        .replace('\\', "/")
        .to_uppercase();

    let matched = match_existing_repository(&added.repositories, with_slashes.as_ref());

    assert_eq!(matched, added.repositories.first());
}

#[test]
fn removes_a_repository() {
    let test = TestRepository::empty();
    let storage = storage();
    let added = add(&test, &storage, test.path().to_path_buf());
    let id = added.repositories.first().unwrap().id;

    remove_repository(&storage, id).unwrap();

    assert_eq!(load_repositories(&storage).unwrap().len(), 0);
}

#[test]
fn remembers_the_selected_repository() {
    let storage = storage();
    assert_eq!(last_selected_repository_id(&storage).unwrap(), None);

    remember_selected_repository(&storage, Some(42)).unwrap();
    assert_eq!(last_selected_repository_id(&storage).unwrap(), Some(42));

    remember_selected_repository(&storage, None).unwrap();
    assert_eq!(last_selected_repository_id(&storage).unwrap(), None);
}
