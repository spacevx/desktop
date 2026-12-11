use desktop_models::BranchName;

use super::name;
use crate::{
    TaskOrigin,
    remote::{
        add_remote, get_remote_head, get_remote_url, remove_remote, set_remote_url,
        update_remote_head,
    },
    test_support::{
        TestRepository, block_on, empty_repository, empty_repository_on, git, remote_named,
    },
};

const REMOTE_NAMES: [&str; 2] = ["origin", "--remote"];

fn remote_head(repository: &TestRepository, remote: &str) -> String {
    repository
        .git(&["symbolic-ref", &format!("refs/remotes/{remote}/HEAD")])
        .stdout_text()
        .into_owned()
}

fn configured_url(repository: &TestRepository, remote: &str) -> String {
    repository.text(&["config", "--get", &format!("remote.{remote}.url")])
}

fn updates_the_remote_head(remote_name: &str, origin: TaskOrigin) {
    let repository = empty_repository();
    let upstream = empty_repository_on("main");
    upstream.git(&["commit", "--allow-empty", "-m", "Initial commit"]);
    upstream.git(&["branch", "next"]);
    let upstream_path = upstream.path_text();
    repository.git(&["remote", "add", "--", remote_name, &upstream_path]);
    repository.git(&[
        "fetch",
        "--",
        &upstream_path,
        &format!("+refs/heads/*:refs/remotes/{remote_name}/*"),
    ]);
    let remote = remote_named(remote_name, &upstream_path);
    let git = git();

    block_on(update_remote_head(
        &git,
        &repository.repository,
        &remote,
        origin,
    ))
    .unwrap();
    assert_eq!(
        remote_head(&repository, remote_name),
        format!("refs/remotes/{remote_name}/main\n")
    );
    let head = block_on(get_remote_head(&git, &repository.repository, &remote.name)).unwrap();
    assert_eq!(head, Some(BranchName::new("main").unwrap()));

    upstream.git(&["symbolic-ref", "HEAD", "refs/heads/next"]);
    block_on(update_remote_head(
        &git,
        &repository.repository,
        &remote,
        origin,
    ))
    .unwrap();
    assert_eq!(
        remote_head(&repository, remote_name),
        format!("refs/remotes/{remote_name}/next\n")
    );
}

#[test]
fn update_remote_head_updates_the_head_for_a_user_initiated_task() {
    for remote_name in REMOTE_NAMES {
        updates_the_remote_head(remote_name, TaskOrigin::UserInitiated);
    }
}

#[test]
fn update_remote_head_updates_the_head_for_a_background_task() {
    for remote_name in REMOTE_NAMES {
        updates_the_remote_head(remote_name, TaskOrigin::Background);
    }
}

#[test]
fn update_remote_head_tolerates_a_missing_remote() {
    for remote_name in REMOTE_NAMES {
        let repository = empty_repository();
        let remote = remote_named(remote_name, &repository.path_text());
        block_on(update_remote_head(
            &git(),
            &repository.repository,
            &remote,
            TaskOrigin::UserInitiated,
        ))
        .unwrap();
    }
}

#[test]
fn get_remote_head_is_missing_before_the_remote_head_is_known() {
    for remote_name in REMOTE_NAMES {
        let repository = empty_repository();
        let head = block_on(get_remote_head(
            &git(),
            &repository.repository,
            &name(remote_name),
        ));
        assert_eq!(head.unwrap(), None);
    }
}

#[test]
fn get_remote_url_reads_the_fetch_url() {
    for remote_name in REMOTE_NAMES {
        let repository = empty_repository();
        let url = "/path/with spaces/repository";
        repository.git(&["remote", "add", "--", remote_name, url]);
        let push_url_key = format!("remote.{remote_name}.pushurl");
        repository.git(&["config", &push_url_key, "/push-only"]);

        let actual = block_on(get_remote_url(
            &git(),
            &repository.repository,
            &name(remote_name),
        ));
        assert_eq!(actual.unwrap().as_deref(), Some(url));
    }
}

#[test]
fn get_remote_url_returns_nothing_for_a_missing_remote() {
    for remote_name in REMOTE_NAMES {
        let repository = empty_repository();
        let actual = block_on(get_remote_url(
            &git(),
            &repository.repository,
            &name(remote_name),
        ));
        assert_eq!(actual.unwrap(), None);
    }
}

#[test]
fn set_remote_url_sets_the_url_literally() {
    for remote_name in REMOTE_NAMES {
        for url in ["/path/with spaces/repository", "--push"] {
            let repository = empty_repository();
            repository.git(&["remote", "add", "--", remote_name, "/original"]);

            block_on(set_remote_url(
                &git(),
                &repository.repository,
                &name(remote_name),
                url,
            ))
            .unwrap();

            assert_eq!(configured_url(&repository, remote_name), url);
        }
    }
}

#[test]
fn set_remote_url_rejects_a_missing_remote() {
    for remote_name in REMOTE_NAMES {
        let repository = empty_repository();
        let result = block_on(set_remote_url(
            &git(),
            &repository.repository,
            &name(remote_name),
            "/replacement",
        ));
        assert!(result.is_err());
    }
}

#[test]
fn remove_remote_removes_the_remote_without_changing_other_remotes() {
    for remote_name in REMOTE_NAMES {
        let repository = empty_repository();
        repository.git(&["remote", "add", "--", remote_name, "/repository"]);
        repository.git(&["remote", "add", "--", "retained", "/retained"]);

        block_on(remove_remote(
            &git(),
            &repository.repository,
            &name(remote_name),
        ))
        .unwrap();

        assert_eq!(repository.git(&["remote"]).stdout_text(), "retained\n");
    }
}

#[test]
fn remove_remote_ignores_a_missing_remote() {
    for remote_name in REMOTE_NAMES {
        let repository = empty_repository();
        block_on(remove_remote(
            &git(),
            &repository.repository,
            &name(remote_name),
        ))
        .unwrap();
    }
}

#[test]
fn add_remote_adds_the_url_literally() {
    for remote_name in REMOTE_NAMES {
        for url in ["/path/with spaces/repository", "--mirror"] {
            let repository = empty_repository();

            let remote = block_on(add_remote(
                &git(),
                &repository.repository,
                &name(remote_name),
                url,
            ))
            .unwrap();

            assert_eq!(remote, remote_named(remote_name, url));
            assert_eq!(configured_url(&repository, remote_name), url);
        }
    }
}

#[test]
fn add_remote_rejects_duplicate_remote_names() {
    let repository = empty_repository();
    let git = git();
    block_on(add_remote(
        &git,
        &repository.repository,
        &name("origin"),
        "/original",
    ))
    .unwrap();

    let duplicate = block_on(add_remote(
        &git,
        &repository.repository,
        &name("origin"),
        "/replacement",
    ));
    assert!(duplicate.is_err());
    assert_eq!(configured_url(&repository, "origin"), "/original");
}
