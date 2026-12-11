use std::{
    fs,
    path::{Path, PathBuf},
};

use desktop_git::{RepositoryIdentifier, parse_repository_identifier};

use super::{
    CloneDestinationProblem, clone_destination_problem, clone_path_for_url,
    clone_path_in_directory, clone_url, cloned_repository_name,
};

const DEFAULT_DIRECTORY: &str = r"C:\Users\octocat\Documents\GitHub";

fn identifier(url: &str) -> Option<RepositoryIdentifier> {
    parse_repository_identifier(url)
}

fn path_for(current: &str, previous: &str, entered: &str) -> PathBuf {
    clone_path_for_url(
        Path::new(current),
        identifier(previous).as_ref(),
        identifier(entered).as_ref(),
    )
}

#[test]
fn appends_the_repository_name_to_the_default_directory() {
    assert_eq!(
        path_for(DEFAULT_DIRECTORY, "", "https://github.com/desktop/desktop"),
        PathBuf::from(r"C:\Users\octocat\Documents\GitHub\desktop")
    );
    assert_eq!(
        path_for(DEFAULT_DIRECTORY, "", "hubot/cool-repo"),
        PathBuf::from(r"C:\Users\octocat\Documents\GitHub\cool-repo")
    );
}

#[test]
fn replaces_the_previous_repository_name() {
    assert_eq!(
        path_for(
            r"C:\Users\octocat\Documents\GitHub\desktop",
            "desktop/desktop",
            "git@github.com:desktop/dugite.git"
        ),
        PathBuf::from(r"C:\Users\octocat\Documents\GitHub\dugite")
    );
}

#[test]
fn removes_the_previous_repository_name_when_the_url_is_cleared() {
    assert_eq!(
        path_for(
            r"C:\Users\octocat\Documents\GitHub\desktop",
            "desktop/desktop",
            ""
        ),
        PathBuf::from(DEFAULT_DIRECTORY)
    );
}

#[test]
fn keeps_the_path_while_the_url_cannot_be_parsed() {
    assert_eq!(
        path_for(DEFAULT_DIRECTORY, "", "desktop"),
        PathBuf::from(DEFAULT_DIRECTORY)
    );
}

#[test]
fn appends_the_repository_name_to_a_chosen_directory() {
    let chosen = Path::new(r"D:\source");
    assert_eq!(
        clone_path_in_directory(chosen, identifier("desktop/desktop.git").as_ref()),
        PathBuf::from(r"D:\source\desktop")
    );
    assert_eq!(clone_path_in_directory(chosen, None), chosen);
}

#[test]
fn clones_a_complete_url_as_entered() {
    for url in [
        "https://github.com/desktop/desktop.git",
        "git@github.com:desktop/desktop.git",
        "https://example.com/team/project",
    ] {
        assert_eq!(clone_url(&format!("  {url} ")), url);
    }
}

#[test]
fn expands_an_owner_and_name_shortcut_to_its_dot_com_url() {
    assert_eq!(
        clone_url("hubot/cool-repo"),
        "https://github.com/hubot/cool-repo.git"
    );
    assert_eq!(
        clone_url("desktop/desktop.git"),
        "https://github.com/desktop/desktop.git"
    );
}

#[test]
fn clones_a_local_path_as_entered() {
    for path in [r"C:\source/desktop", "../desktop", r"D:\source\desktop"] {
        assert_eq!(clone_url(path), path);
    }
}

#[test]
fn accepts_a_missing_or_empty_destination() {
    let directory = tempfile::tempdir().unwrap();

    assert_eq!(clone_destination_problem(directory.path()), None);
    assert_eq!(
        clone_destination_problem(&directory.path().join("missing")),
        None
    );
}

#[test]
fn rejects_a_destination_that_contains_files() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(directory.path().join("file.txt"), "contents").unwrap();

    assert_eq!(
        clone_destination_problem(directory.path()),
        Some(CloneDestinationProblem::ContainsFiles)
    );
}

#[test]
fn rejects_a_destination_that_is_a_file() {
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("file.txt");
    fs::write(&file, "contents").unwrap();

    assert_eq!(
        clone_destination_problem(&file),
        Some(CloneDestinationProblem::IsFile)
    );
}

#[test]
fn names_a_cloned_repository_after_the_last_segment_of_its_url() {
    assert_eq!(
        cloned_repository_name("https://github.com/desktop/desktop.git"),
        "desktop"
    );
    assert_eq!(
        cloned_repository_name("https://github.com/desktop/desktop/"),
        "desktop"
    );
    assert_eq!(cloned_repository_name("C:\\fixtures\\origin.git"), "origin");
    assert_eq!(cloned_repository_name("desktop"), "desktop");
}
