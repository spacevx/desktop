use std::sync::{Arc, Mutex};

use crate::{
    GitCommand, GitError, GitErrorKind,
    test_support::{block_on, empty_directory, empty_repository, fixture_repository, git},
};

fn assert_send<T: Send>(value: T) -> T {
    value
}

#[test]
fn runs_the_bundled_git() {
    let directory = empty_directory();
    let git = git();
    let future =
        assert_send(git.run(GitCommand::new("version", directory.path()).arg("--version")));
    let output = block_on(future).unwrap();
    assert_eq!(output.exit_code, 0);
    assert!(output.stdout_text().starts_with("git version 2."));
    assert_eq!(output.error, None);
}

#[test]
fn fails_with_the_parsed_error_outside_a_repository() {
    let directory = empty_directory();
    let command = GitCommand::new("status", directory.path()).args(["status"]);
    let error = block_on(git().run(command)).unwrap_err();
    assert!(error.is_kind(GitErrorKind::NotAGitRepository));
    assert_eq!(error.to_string(), "This is not a git repository.");
    let failure = error.failure().unwrap();
    assert!(!failure.is_raw_message);
    assert_eq!(failure.output.exit_code, 128);
    assert_eq!(failure.arguments, ["status"]);
}

#[test]
fn returns_an_expected_error_as_output() {
    let directory = empty_directory();
    let command = GitCommand::new("status", directory.path())
        .arg("status")
        .expected_errors(&[GitErrorKind::NotAGitRepository]);
    let output = block_on(git().run(command)).unwrap();
    assert_eq!(output.error, Some(GitErrorKind::NotAGitRepository));
    assert_eq!(
        output.error_description.as_deref(),
        Some("This is not a git repository.")
    );
}

#[test]
fn accepts_additional_success_exit_codes() {
    let repository = empty_repository();
    let command = GitCommand::new("config", repository.path())
        .args(["config", "--get", "desktop.missing"])
        .success_exit_codes(&[0, 1]);
    let output = block_on(git().run(command)).unwrap();
    assert_eq!(output.exit_code, 1);
    assert_eq!(output.error, None);
}

#[test]
fn uses_the_raw_output_for_an_unknown_error() {
    let repository = empty_repository();
    let command = GitCommand::new("unknown", repository.path()).arg("not-a-command");
    let error = block_on(git().run(command)).unwrap_err();
    assert_eq!(error.kind(), None);
    let failure = error.failure().unwrap();
    assert!(failure.is_raw_message);
    assert!(failure.message.contains("not-a-command"));
}

#[test]
fn passes_standard_input_and_environment_variables() {
    let repository = empty_repository();
    let command = GitCommand::new("hash-object", repository.path())
        .args(["hash-object", "--stdin"])
        .stdin("hello\n");
    let output = block_on(git().run(command)).unwrap();
    assert_eq!(
        output.stdout_text().trim(),
        "ce013625030ba8dba906f756967f9e9ca394464a"
    );

    let command = GitCommand::new("var", repository.path())
        .args(["var", "GIT_AUTHOR_IDENT"])
        .env("GIT_AUTHOR_NAME", "Mona Lisa");
    let output = block_on(git().run(command)).unwrap();
    assert!(
        output
            .stdout_text()
            .starts_with("Mona Lisa <joe.bloggs@somewhere.com>")
    );
}

#[test]
fn reports_standard_error_lines_while_running() {
    let repository = empty_repository();
    let lines = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&lines);
    let command = GitCommand::new("unknown", repository.path())
        .arg("not-a-command")
        .on_stderr_line(move |line| sink.lock().unwrap().push(line.to_owned()));
    let error = block_on(git().run(command)).unwrap_err();
    assert!(matches!(error, GitError::Command(_)));
    assert!(
        lines
            .lock()
            .unwrap()
            .iter()
            .any(|line| line.contains("not-a-command"))
    );
}

#[test]
fn copies_fixture_repositories() {
    let repository = fixture_repository("test-repo");
    let output = repository.git(&["rev-parse", "--is-inside-work-tree"]);
    assert_eq!(output.stdout_text().trim(), "true");
}

#[test]
fn commits_in_an_empty_repository() {
    let repository = empty_repository();
    repository.write("README.md", "# Hello\n");
    repository.commit_all("Initial commit");
    let output = repository.git(&["log", "--format=%an <%ae>%n%s"]);
    assert_eq!(
        output.stdout_text(),
        "Joe Bloggs <joe.bloggs@somewhere.com>\nInitial commit\n"
    );
}
