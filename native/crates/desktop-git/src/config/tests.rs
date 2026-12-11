use std::{fs, path::Path};

use super::{
    ConfigScope, add_safe_directory, get_boolean_config_value, get_config_value,
    get_global_config_path, remove_config_value, set_config_value,
};
use crate::{
    GitCommand,
    paths::with_forward_slashes,
    test_support::{
        block_on, fixture_repository, git, git_with_global_config, git_with_ownership_check,
    },
};

#[test]
fn looks_up_config_values() {
    let repository = fixture_repository("test-repo");
    let scope = ConfigScope::Repository(&repository.repository);
    let bare = block_on(get_config_value(&git(), scope, "core.bare")).unwrap();
    assert_eq!(bare.as_deref(), Some("false"));
    let missing = block_on(get_config_value(&git(), scope, "core.the-meaning-of-life")).unwrap();
    assert_eq!(missing, None);
}

#[test]
fn sets_and_removes_repository_values() {
    let repository = fixture_repository("test-repo");
    let scope = ConfigScope::RepositoryLocal(&repository.repository);
    block_on(set_config_value(&git(), scope, "desktop.test", "value")).unwrap();
    let value = block_on(get_config_value(&git(), scope, "desktop.test")).unwrap();
    assert_eq!(value.as_deref(), Some("value"));
    block_on(remove_config_value(&git(), scope, "desktop.test")).unwrap();
    assert_eq!(
        block_on(get_config_value(&git(), scope, "desktop.test")).unwrap(),
        None
    );
}

#[test]
fn picks_up_config_parameters_from_the_environment() {
    let repository = fixture_repository("test-repo");
    let without = GitCommand::new("config", repository.path())
        .args(["config", "desktop.test"])
        .success_exit_codes(&[1]);
    assert_eq!(block_on(git().run(without)).unwrap().stdout_text(), "");

    let with = GitCommand::new("config", repository.path())
        .args(["config", "desktop.test"])
        .env("GIT_CONFIG_PARAMETERS", "'desktop.test=1'");
    assert_eq!(block_on(git().run(with)).unwrap().stdout_text(), "1\n");

    let precedence = GitCommand::new("config", repository.path())
        .args(["config", "user.name"])
        .env("GIT_CONFIG_PARAMETERS", "'user.name=foobar'")
        .env("GIT_CONFIG_COUNT", "1")
        .env("GIT_CONFIG_KEY_0", "user.name")
        .env("GIT_CONFIG_VALUE_0", "baz");
    assert_eq!(
        block_on(git().run(precedence)).unwrap().stdout_text(),
        "foobar\n"
    );
}

#[test]
fn gets_the_global_config_path() {
    let (git, home) = git_with_global_config("[user]\n\tname = bar\n");
    let path = block_on(get_global_config_path(&git)).unwrap();
    assert_eq!(
        dunce::canonicalize(path).unwrap(),
        dunce::canonicalize(home.path().join(".gitconfig")).unwrap()
    );
}

#[test]
fn replaces_all_entries_of_a_global_value() {
    let (git, _home) = git_with_global_config("[foo]\n\tbar = first\n\tbar = second\n");
    block_on(set_config_value(
        &git,
        ConfigScope::Global,
        "foo.bar",
        "the correct value",
    ))
    .unwrap();
    let value = block_on(get_config_value(&git, ConfigScope::Global, "foo.bar")).unwrap();
    assert_eq!(value.as_deref(), Some("the correct value"));
}

#[test]
fn reads_global_boolean_values() {
    let (git, _home) = git_with_global_config("");
    for (text, expected) in [
        ("false", false),
        ("off", false),
        ("no", false),
        ("0", false),
        ("true", true),
        ("yes", true),
        ("on", true),
        ("1", true),
    ] {
        block_on(set_config_value(&git, ConfigScope::Global, "foo.bar", text)).unwrap();
        let value = block_on(get_boolean_config_value(
            &git,
            ConfigScope::Global,
            "foo.bar",
        ));
        assert_eq!(value.unwrap(), Some(expected), "{text}");
    }
    let missing = block_on(get_boolean_config_value(
        &git,
        ConfigScope::Global,
        "foo.missing",
    ));
    assert_eq!(missing.unwrap(), None);
}

#[test]
fn rejects_safe_directories_that_are_not_exact() {
    let (git, home) = git_with_ownership_check();
    let config = home.path().join(".gitconfig");
    let before = fs::read_to_string(&config).unwrap();
    for value in [
        "*",
        "/*",
        "/shared/*",
        "~/repository",
        "%(prefix)/repository",
        "relative",
    ] {
        assert!(
            block_on(add_safe_directory(&git, Path::new(value))).is_err(),
            "{value}"
        );
    }
    assert_eq!(fs::read_to_string(&config).unwrap(), before);
}

#[test]
fn adds_a_safe_directory_once() {
    let repository = fixture_repository("test-repo");
    let (git, _home) = git_with_ownership_check();
    block_on(add_safe_directory(&git, repository.path())).unwrap();
    block_on(add_safe_directory(&git, repository.path())).unwrap();
    let command = GitCommand::new("config", repository.path()).args([
        "config",
        "--global",
        "-z",
        "--get-all",
        "safe.directory",
    ]);
    let output = block_on(git.run(command)).unwrap();
    let expected = with_forward_slashes(&dunce::canonicalize(repository.path()).unwrap());
    assert_eq!(
        output.stdout_text().split('\0').collect::<Vec<_>>(),
        ["", expected.as_str(), ""]
    );
    let status = GitCommand::new("status", repository.path()).arg("status");
    assert!(block_on(git.run(status)).is_ok());
}
