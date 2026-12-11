use std::fs;

use super::{
    name,
    separators::{configure, discovered, isolated_git},
};
use crate::{
    ConfigScope, get_config_value,
    remote::{get_remote_url, get_remotes},
    test_support::{block_on, empty_directory, empty_repository, git, remote_named},
};

const REWRITE_SCHEME: &str = "desktop-remote-test:";

#[test]
fn returns_each_configured_remote_once_in_alphabetical_order() {
    let repository = empty_repository();
    let mut names = ["z-last", "origin", "has.dots", "--remote", "A"];
    for remote in names {
        let key = format!("remote.{remote}.url");
        configure(&repository, &key, &format!("/fetch/{remote}"));
        repository.git(&["config", "--add", &key, &format!("/second/{remote}")]);
        configure(
            &repository,
            &format!("remote.{remote}.pushurl"),
            &format!("/push/{remote}"),
        );
    }

    names.sort_unstable();
    let expected = names.map(|remote| remote_named(remote, &format!("/fetch/{remote}")));
    assert_eq!(discovered(&repository), expected);
}

#[test]
fn resolves_fetch_url_rewrites_without_using_the_push_url() {
    let repository = empty_repository();
    configure(&repository, "url./resolved/.insteadOf", REWRITE_SCHEME);
    configure(
        &repository,
        "url./longer-match/.insteadOf",
        "desktop-remote-test:project/",
    );
    configure(
        &repository,
        "remote.origin.url",
        "desktop-remote-test:project/repository",
    );
    configure(&repository, "remote.origin.pushurl", "/push-only");

    assert_eq!(
        discovered(&repository),
        [remote_named("origin", "/longer-match/repository")]
    );
}

#[test]
fn reads_remotes_and_url_rewrites_from_included_configuration() {
    let repository = empty_repository();
    let included = repository.path().join(".git").join("included-config");
    fs::write(
        &included,
        "[remote \"included\"]\nurl = desktop-remote-test:repository\n[url \"/resolved/\"]\ninsteadOf = desktop-remote-test:\n",
    )
    .unwrap();
    configure(&repository, "include.path", &included.to_string_lossy());

    assert_eq!(
        discovered(&repository),
        [remote_named("included", "/resolved/repository")]
    );
}

fn lists_unused_remotes_without_changing_credential_policy(is_rewritten: bool) {
    let repository = empty_repository();
    let origin_url = "https://example.invalid/healthy.git";
    let unused_url = "https://fixture-user:fixture-password@example.invalid/unused.git";
    configure(&repository, "remote.origin.url", origin_url);
    if is_rewritten {
        configure(
            &repository,
            "remote.unused.url",
            "desktop-remote-test:unused.git",
        );
        configure(
            &repository,
            "url.https://fixture-user:fixture-password@example.invalid/.insteadOf",
            REWRITE_SCHEME,
        );
    } else {
        configure(&repository, "remote.unused.url", unused_url);
    }
    configure(&repository, "transfer.credentialsInUrl", "die");
    configure(&repository, "protocol.allow", "never");

    assert_eq!(
        discovered(&repository),
        [
            remote_named("origin", origin_url),
            remote_named("unused", unused_url)
        ]
    );
    let scope = ConfigScope::Repository(&repository.repository);
    let policy = block_on(get_config_value(&git(), scope, "transfer.credentialsInUrl"));
    assert_eq!(policy.unwrap().as_deref(), Some("die"));

    let transfer = repository.run(&["fetch", "--", "unused"], &[128]);
    assert!(
        transfer
            .stderr_text()
            .contains("uses plaintext credentials")
    );
}

#[test]
fn lists_unused_remotes_with_credentials_without_changing_credential_policy() {
    lists_unused_remotes_without_changing_credential_policy(false);
}

#[test]
fn lists_unused_rewritten_remotes_without_changing_credential_policy() {
    lists_unused_remotes_without_changing_credential_policy(true);
}

fn reads_scoped_remotes_only_when_inside_a_repository(scope: &str) {
    let repository = empty_repository();
    let config = repository
        .path()
        .join(".git")
        .join(format!("{scope}-config"));
    fs::write(
        &config,
        format!(
            "[remote \"{scope}\"]\nurl = desktop-remote-test:repository\n[url \"/{scope}/\"]\ninsteadOf = desktop-remote-test:\n"
        ),
    )
    .unwrap();
    let git = if scope == "global" {
        isolated_git().with_variable("GIT_CONFIG_GLOBAL", &config)
    } else {
        git()
            .with_variable("GIT_CONFIG_SYSTEM", &config)
            .with_variable("GIT_CONFIG_NOSYSTEM", "0")
    };

    let inside = block_on(get_remotes(&git, &repository.repository)).unwrap();
    assert_eq!(
        inside,
        [remote_named(scope, &format!("/{scope}/repository"))]
    );
    let outside = block_on(get_remotes(&git, &empty_directory().repository)).unwrap();
    assert_eq!(outside, []);
}

#[test]
fn reads_global_remotes_only_when_inside_a_repository() {
    reads_scoped_remotes_only_when_inside_a_repository("global");
}

#[test]
fn reads_system_remotes_only_when_inside_a_repository() {
    reads_scoped_remotes_only_when_inside_a_repository("system");
}

#[test]
fn returns_partial_clone_urls_without_display_annotations() {
    let repository = empty_repository();
    configure(&repository, "remote.origin.url", "/fetch");
    configure(&repository, "remote.origin.promisor", "true");
    configure(&repository, "remote.origin.partialclonefilter", "blob:none");

    assert_eq!(discovered(&repository), [remote_named("origin", "/fetch")]);
}

#[test]
fn omits_remotes_without_a_fetch_url() {
    let repository = empty_repository();
    configure(&repository, "remote.empty.url", "");
    configure(&repository, "remote.push-only.pushurl", "/push");
    configure(
        &repository,
        "remote.fetch-only.fetch",
        "+refs/heads/*:refs/remotes/fetch-only/*",
    );
    configure(&repository, "remote.origin.url", "/fetch");

    assert_eq!(discovered(&repository), [remote_named("origin", "/fetch")]);
}

#[test]
fn honors_empty_url_entries_that_reset_previous_urls() {
    let repository = empty_repository();
    for remote in ["cleared", "replaced"] {
        for url in ["/original", ""] {
            repository.git(&["config", "--add", &format!("remote.{remote}.url"), url]);
        }
    }
    repository.git(&["config", "--add", "remote.replaced.url", "/replacement"]);

    assert_eq!(
        discovered(&repository),
        [remote_named("replaced", "/replacement")]
    );
}

#[test]
fn returns_no_remotes_for_an_empty_repository() {
    assert_eq!(discovered(&empty_repository()), []);
}

#[test]
fn returns_no_remotes_outside_a_repository() {
    assert_eq!(discovered(&empty_directory()), []);
}

#[test]
fn reports_invalid_repository_configuration() {
    let repository = empty_repository();
    fs::write(repository.path().join(".git").join("config"), "[invalid").unwrap();

    let remotes = block_on(get_remotes(&isolated_git(), &repository.repository));
    assert!(remotes.unwrap_err().to_string().contains("bad config"));
    let url = block_on(get_remote_url(
        &isolated_git(),
        &repository.repository,
        &name("origin"),
    ));
    assert!(url.unwrap_err().to_string().contains("bad config"));
}

#[test]
fn reports_a_remote_url_without_a_configured_value() {
    let repository = empty_repository();
    fs::write(
        repository.path().join(".git").join("config"),
        "[remote \"origin\"]\nurl\n",
    )
    .unwrap();

    let remotes = block_on(get_remotes(&isolated_git(), &repository.repository));
    assert!(
        remotes
            .unwrap_err()
            .to_string()
            .contains("Remote URL configuration is missing a value")
    );
}
