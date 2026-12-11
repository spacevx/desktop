mod discovery;
mod management;
mod separators;

use desktop_models::{Remote, RemoteName};

use super::{add_remote, get_remotes, remove_remote, set_remote_url};
use crate::{
    ConfigScope, set_config_value,
    test_support::{
        TestRepository, block_on, empty_directory, empty_repository, fixture_repository, git,
    },
};

const REMOTE_NAME: &str = "origin";
const REMOTE_URL: &str = "https://fakeweb.com/owner/name";
const NEW_URL: &str = "https://github.com/desktop/desktop";
const UNREACHABLE_URL: &str = "https://github.com/desktop/not-found.git";

fn name(text: &str) -> RemoteName {
    RemoteName::new(text).unwrap()
}

fn remotes(repository: &TestRepository) -> Vec<Remote> {
    block_on(get_remotes(&git(), &repository.repository)).unwrap()
}

fn default_remote(remotes: &[Remote]) -> Option<&Remote> {
    remotes
        .iter()
        .find(|remote| remote.name.as_str() == "origin")
        .or_else(|| remotes.first())
}

#[test]
fn get_remotes_returns_both_remotes() {
    let repository = fixture_repository("repo-with-multiple-remotes");
    block_on(add_remote(
        &git(),
        &repository.repository,
        &name("spaces-in-path"),
        "/path/with spaces/foo",
    ))
    .unwrap();
    let name_with_owner = "shiftkey/friendly-bassoon.git";

    let result = remotes(&repository);

    block_on(set_config_value(
        &git(),
        ConfigScope::Repository(&repository.repository),
        "remote.bassoon.partialclonefilter",
        "foo",
    ))
    .unwrap();

    assert_eq!(result[0].name.as_str(), "bassoon");
    assert!(result[0].url.ends_with(name_with_owner));
    assert_eq!(result[1].name.as_str(), "origin");
    assert!(result[1].url.ends_with(name_with_owner));
    assert_eq!(result[2].name.as_str(), "spaces-in-path");
    assert_eq!(result[2].url, "/path/with spaces/foo");
}

#[test]
fn get_remotes_returns_remotes_sorted_alphabetically() {
    let repository = empty_repository();
    for remote in ["X", "A", "L", "T", "D"] {
        repository.git(&["remote", "add", remote, UNREACHABLE_URL]);
    }

    let names: Vec<String> = remotes(&repository)
        .iter()
        .map(|remote| remote.name.to_string())
        .collect();
    assert_eq!(names, ["A", "D", "L", "T", "X"]);
}

#[test]
fn get_remotes_returns_nothing_for_a_directory_without_a_git_directory() {
    let directory = empty_directory();
    assert_eq!(remotes(&directory).len(), 0);
}

#[test]
fn get_remotes_returns_a_promisor_remote() {
    let repository = empty_repository();
    repository.git(&["remote", "add", "hasBlobFilter", UNREACHABLE_URL]);
    repository.git(&["config", "remote.hasBlobFilter.promisor", "true"]);
    repository.git(&[
        "config",
        "remote.hasBlobFilter.partialclonefilter",
        "blob:none",
    ]);

    let listing = repository.text(&["remote", "-v"]);
    assert!(listing.contains(&format!("{UNREACHABLE_URL} (fetch) [blob:none]")));

    let result = remotes(&repository);
    assert_eq!(result.len(), 1);
    assert_eq!(result[0].name.as_str(), "hasBlobFilter");
}

#[test]
fn default_remote_is_missing_without_remotes() {
    assert_eq!(default_remote(&[]), None);
}

#[test]
fn default_remote_is_origin_when_several_remotes_are_found() {
    let repository = fixture_repository("repo-with-multiple-remotes");
    let remotes = remotes(&repository);
    assert_eq!(default_remote(&remotes).unwrap().name.as_str(), "origin");
}

#[test]
fn default_remote_is_another_remote_when_origin_is_removed() {
    let repository = fixture_repository("repo-with-multiple-remotes");
    block_on(remove_remote(
        &git(),
        &repository.repository,
        &name("origin"),
    ))
    .unwrap();

    let remotes = remotes(&repository);
    assert_eq!(default_remote(&remotes).unwrap().name.as_str(), "bassoon");
}

#[test]
fn default_remote_is_missing_for_a_new_repository() {
    let repository = empty_repository();
    assert_eq!(default_remote(&remotes(&repository)), None);
}

#[test]
fn add_remote_can_set_origin_and_return_it_as_default() {
    let repository = empty_repository();
    block_on(add_remote(
        &git(),
        &repository.repository,
        &name("origin"),
        NEW_URL,
    ))
    .unwrap();

    let remotes = remotes(&repository);
    assert_eq!(default_remote(&remotes).unwrap().name.as_str(), "origin");
}

#[test]
fn remove_remote_silently_fails_when_the_remote_is_not_defined() {
    let repository = empty_repository();
    block_on(remove_remote(
        &git(),
        &repository.repository,
        &name("origin"),
    ))
    .unwrap();
}

#[test]
fn set_remote_url_can_set_the_url_of_an_existing_remote() {
    let repository = empty_repository();
    let git = git();
    block_on(add_remote(
        &git,
        &repository.repository,
        &name(REMOTE_NAME),
        REMOTE_URL,
    ))
    .unwrap();
    block_on(set_remote_url(
        &git,
        &repository.repository,
        &name(REMOTE_NAME),
        NEW_URL,
    ))
    .unwrap();

    let remotes = remotes(&repository);
    assert_eq!(remotes.len(), 1);
    assert_eq!(remotes[0].url, NEW_URL);
}

#[test]
fn set_remote_url_fails_for_an_unknown_remote_name() {
    let repository = empty_repository();
    let git = git();
    block_on(add_remote(
        &git,
        &repository.repository,
        &name(REMOTE_NAME),
        REMOTE_URL,
    ))
    .unwrap();
    let result = block_on(set_remote_url(
        &git,
        &repository.repository,
        &name("none"),
        NEW_URL,
    ));
    assert!(result.is_err());

    let remotes = remotes(&repository);
    assert_eq!(remotes.len(), 1);
    assert_eq!(remotes[0].url, REMOTE_URL);
}
