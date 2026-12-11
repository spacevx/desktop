mod fallback_account;
mod transport_policy;

use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

use desktop_models::{BranchName, CloneOptions, CloneProgress};

use super::{CloneProgressCallback, CloneRequest, clone, clone_in_environment};
use crate::{
    EnvironmentMap, Git, GitError,
    test_support::{
        TestRepository, block_on, empty_directory, empty_repository, git, git_text_in, make_commit,
    },
};

const REMOTE_URL: &str = "https://example.com/repo.git";

fn create_empty_bare_repository() -> (TestRepository, PathBuf) {
    let parent = empty_directory();
    let bare = parent.path().join("remote.git");
    parent.git(&["init", "--bare", &bare.to_string_lossy()]);
    (parent, bare)
}

fn source_with_commit() -> TestRepository {
    let source = empty_repository();
    make_commit(&source, &[("README.md", "hello")], "initial commit");
    source
}

fn clone_with(
    git: &Git,
    allowed_protocols: Option<&str>,
    url: &str,
    destination: &Path,
) -> Result<(), GitError> {
    let mut git = git.clone();
    let mut environment = EnvironmentMap::default();
    if let Some(allowed_protocols) = allowed_protocols {
        environment.set("GIT_ALLOW_PROTOCOL", allowed_protocols);
        git = git.with_variable("GIT_ALLOW_PROTOCOL", allowed_protocols);
    }
    let request = CloneRequest {
        url,
        path: destination,
        options: &CloneOptions::default(),
    };
    block_on(clone_in_environment(&git, &environment, request, None))
}

fn sensitive_location_error(destination: &Path) -> String {
    let result = block_on(clone(
        &git(),
        REMOTE_URL,
        destination,
        &CloneOptions::default(),
        None,
    ));
    result.unwrap_err().to_string()
}

#[test]
fn clones_a_local_repository() {
    let source = source_with_commit();
    let parent = empty_directory();
    let clone_path = parent.path().join("cloned");

    block_on(clone(
        &git(),
        &source.path_text(),
        &clone_path,
        &CloneOptions::default(),
        None,
    ))
    .unwrap();

    assert!(clone_path.join(".git").exists());
    assert!(clone_path.join("README.md").exists());
}

#[test]
fn clones_with_a_specific_branch() {
    let source = source_with_commit();
    source.git(&["branch", "feature"]);
    source.git(&["checkout", "feature"]);
    make_commit(&source, &[("feature.txt", "feature")], "feature commit");
    source.git(&["checkout", "master"]);
    let parent = empty_directory();
    let clone_path = parent.path().join("cloned");
    let options = CloneOptions {
        branch: Some(BranchName::new("feature").unwrap()),
        ..CloneOptions::default()
    };

    block_on(clone(
        &git(),
        &source.path_text(),
        &clone_path,
        &options,
        None,
    ))
    .unwrap();

    let head = git_text_in(&clone_path, &["rev-parse", "--abbrev-ref", "HEAD"]);
    assert_eq!(head, "feature");
    assert!(clone_path.join("feature.txt").exists());
}

#[test]
fn reports_progress_when_a_callback_is_provided() {
    let source = source_with_commit();
    let parent = empty_directory();
    let clone_path = parent.path().join("cloned");
    let events: Arc<Mutex<Vec<CloneProgress>>> = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&events);
    let callback: CloneProgressCallback =
        Box::new(move |progress| sink.lock().unwrap().push(progress));

    block_on(clone(
        &git(),
        &source.path_text(),
        &clone_path,
        &CloneOptions::default(),
        Some(callback),
    ))
    .unwrap();

    let events = events.lock().unwrap();
    let title = format!("Cloning into {}", clone_path.display());
    let first = events.first().unwrap();
    assert_eq!(first.step.title.as_deref(), Some(title.as_str()));
    assert_eq!(first.step.description, None);
    assert!(first.step.value.abs() < f64::EPSILON);
    assert!(events.len() > 1);
    assert!(events.iter().skip(1).all(|event| {
        event.step.title.as_deref() == Some(title.as_str()) && event.step.description.is_some()
    }));
}

#[test]
fn clones_with_a_custom_default_branch_name() {
    let git = git().with_variable("GIT_CONFIG_PARAMETERS", "'protocol.version=0'");
    let (_parent, source) = create_empty_bare_repository();
    let destination = empty_directory();
    let clone_path = destination.path().join("cloned");
    let options = CloneOptions {
        branch: None,
        default_branch: Some(BranchName::new("trunk").unwrap()),
        ..CloneOptions::default()
    };

    block_on(clone(
        &git,
        &source.to_string_lossy(),
        &clone_path,
        &options,
        None,
    ))
    .unwrap();

    assert!(clone_path.join(".git").exists());
    let head = git_text_in(&clone_path, &["symbolic-ref", "HEAD"]);
    assert_eq!(head, "refs/heads/trunk");
}

#[test]
fn rejects_cloning_into_the_ssh_directory() {
    let home = std::env::home_dir().unwrap();
    let message = sensitive_location_error(&home.join(".ssh").join("malicious-clone"));
    assert!(message.contains("sensitive system location"));
}

#[test]
fn rejects_cloning_into_the_home_directory_root() {
    let home = std::env::home_dir().unwrap();
    let message = sensitive_location_error(&home);
    assert!(message.contains("sensitive system location"));
}

#[test]
fn rejects_cloning_into_the_git_configuration_directory() {
    let home = std::env::home_dir().unwrap();
    let message = sensitive_location_error(&home.join(".config").join("git"));
    assert!(message.contains("sensitive system location"));
}
