use desktop_models::Remote;

use super::name;
use crate::{
    ConfigScope, Git,
    remote::{get_remote_url, get_remotes},
    set_config_value,
    test_support::{TestRepository, block_on, empty_repository, git, remote_named},
};

pub(super) fn isolated_git() -> Git {
    git().with_variable("GIT_CONFIG_NOSYSTEM", "1")
}

pub(super) fn configure(repository: &TestRepository, key: &str, value: &str) {
    let scope = ConfigScope::Repository(&repository.repository);
    block_on(set_config_value(&git(), scope, key, value)).unwrap();
}

pub(super) fn discovered(repository: &TestRepository) -> Vec<Remote> {
    block_on(get_remotes(&isolated_git(), &repository.repository)).unwrap()
}

fn preserves_a_url_containing(separator: &str) {
    let repository = empty_repository();
    let url = format!("/path/with{separator}more\t/another-path (fetch)");
    configure(&repository, "remote.origin.url", &url);

    assert_eq!(discovered(&repository), [remote_named("origin", &url)]);
}

#[test]
fn preserves_a_url_containing_a_line_separator() {
    preserves_a_url_containing("\u{2028}");
}

#[test]
fn preserves_a_url_containing_a_paragraph_separator() {
    preserves_a_url_containing("\u{2029}");
}

#[test]
fn preserves_a_url_containing_a_tab() {
    preserves_a_url_containing("\t");
}

#[test]
fn preserves_a_url_containing_a_carriage_return() {
    preserves_a_url_containing("\r");
}

#[test]
fn preserves_a_url_containing_a_line_feed() {
    preserves_a_url_containing("\n");
}

#[test]
fn preserves_a_url_containing_a_carriage_return_and_line_feed() {
    preserves_a_url_containing("\r\n");
}

#[test]
fn preserves_whitespace_at_both_ends_of_a_url() {
    let repository = empty_repository();
    let url = " \t/path/with spaces\t \r\n";
    configure(&repository, "remote.origin.url", url);

    assert_eq!(discovered(&repository), [remote_named("origin", url)]);
    let fetched = block_on(get_remote_url(
        &isolated_git(),
        &repository.repository,
        &name("origin"),
    ));
    assert_eq!(fetched.unwrap().as_deref(), Some(url));
}

#[test]
fn preserves_separators_in_configured_remote_names() {
    let repository = empty_repository();
    let remote = "remote\u{2028}with\u{2029}separators and.dots";
    configure(&repository, &format!("remote.{remote}.url"), "/fetch");

    assert_eq!(discovered(&repository), [remote_named(remote, "/fetch")]);
}

#[test]
fn omits_remotes_whose_names_git_would_read_as_options_or_that_hold_control_characters() {
    let repository = empty_repository();
    for remote in ["--remote", "with\ttab", "origin"] {
        configure(
            &repository,
            &format!("remote.{remote}.url"),
            &format!("/fetch/{remote}"),
        );
    }

    assert_eq!(
        discovered(&repository),
        [remote_named("origin", "/fetch/origin")]
    );
}
