#![expect(clippy::unwrap_used, reason = "an integration test fails by panicking")]

use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

use desktop_git::{
    CommitFlag, CommitRequest, Git, GitCommand, GitInstallation, HookCallbacks, HookFailure,
    HookFailureResolution, HookInterception, HookProgress, HookStatus, create_commit_with_hooks,
};
use desktop_models::{
    AppFileStatus, AppFileStatusDetail, DiffSelection, InitialSelection, Repository,
    RepositoryPath, WorkingDirectoryFileChange,
};
use futures_lite::future::block_on;
use tempfile::TempDir;

const NO_FLAGS: [CommitFlag; 0] = [];
const PROXY: &str = env!("CARGO_BIN_EXE_desktop-process-proxy");
const PRINTENVZ: &str = env!("CARGO_BIN_EXE_printenvz");
const FAILING_HOOK: &str = "#!/bin/sh\nprintf '\\033[31mlint failed\\033[0m\\n'\necho \"desktop=$GITHUB_DESKTOP index=${GIT_INDEX_FILE:+set} parameters=${GIT_CONFIG_PARAMETERS:-none}\"\nexit 3\n";
const PASSING_HOOK: &str = "#!/bin/sh\necho 'message checked' >&2\n";
const IDENTITY: [(&str, &str); 4] = [
    ("GIT_AUTHOR_NAME", "Mona Lisa"),
    ("GIT_AUTHOR_EMAIL", "mona@example.com"),
    ("GIT_COMMITTER_NAME", "Mona Lisa"),
    ("GIT_COMMITTER_EMAIL", "mona@example.com"),
];

struct Sandbox {
    git: Git,
    repository: Repository,
    _directory: TempDir,
}

fn installation() -> GitInstallation {
    let vendored = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap()
        .join("vendor")
        .join("git");
    GitInstallation::locate()
        .or_else(|_| GitInstallation::at(vendored))
        .unwrap()
}

fn sandbox(hooks: &[(&str, &str)]) -> Sandbox {
    let directory = tempfile::tempdir().unwrap();
    let root = PathBuf::from(
        directory
            .path()
            .canonicalize()
            .unwrap()
            .to_string_lossy()
            .trim_start_matches(r"\\?\"),
    );
    let config = root.join("gitconfig");
    fs::write(&config, "").unwrap();
    let interception = HookInterception::new(PathBuf::from(PROXY), PathBuf::from(PRINTENVZ));
    let git = IDENTITY
        .iter()
        .fold(Git::new(installation()), |git, (key, value)| {
            git.with_variable(*key, *value)
        })
        .with_variable("GIT_CONFIG_GLOBAL", &config)
        .with_variable("GIT_CONFIG_NOSYSTEM", "1")
        .with_hook_interception(Arc::new(interception));
    let path = root.join("work");
    fs::create_dir_all(&path).unwrap();
    block_on(git.run(GitCommand::new("init", &path).args(["init", "-b", "main"]))).unwrap();
    for (name, script) in hooks {
        fs::write(path.join(".git").join("hooks").join(name), script).unwrap();
    }
    fs::write(path.join("notes.md"), "# Notes\n").unwrap();
    Sandbox {
        git,
        repository: Repository::new(RepositoryPath::new(path).unwrap(), 1),
        _directory: directory,
    }
}

#[derive(Default)]
struct Recorder {
    progress: Mutex<Vec<HookProgress>>,
    failures: Mutex<Vec<HookFailure>>,
    output: Arc<Mutex<Vec<u8>>>,
}

fn callbacks(recorder: &Arc<Recorder>, resolution: HookFailureResolution) -> HookCallbacks {
    let progress = Arc::clone(recorder);
    let failures = Arc::clone(recorder);
    HookCallbacks {
        on_progress: Some(Arc::new(move |event| {
            progress.progress.lock().unwrap().push(event);
        })),
        on_failure: Some(Arc::new(move |failure| {
            failures.failures.lock().unwrap().push(failure);
            Box::pin(async move { resolution })
        })),
    }
}

fn commit(
    sandbox: &Sandbox,
    recorder: &Arc<Recorder>,
    resolution: HookFailureResolution,
) -> Result<String, desktop_git::GitError> {
    let files = [WorkingDirectoryFileChange::new(
        "notes.md".to_owned(),
        AppFileStatus::new(AppFileStatusDetail::Untracked),
        DiffSelection::from_initial_selection(InitialSelection::All),
    )];
    let request = CommitRequest {
        message: "Start the notes",
        files: &files,
        flags: &NO_FLAGS,
    };
    let output = Arc::clone(&recorder.output);
    let listener = Box::new(move |chunk: &[u8]| output.lock().unwrap().extend_from_slice(chunk));
    block_on(create_commit_with_hooks(
        &sandbox.git,
        &sandbox.repository,
        &request,
        &callbacks(recorder, resolution),
        Some(listener),
    ))
}

fn statuses(recorder: &Recorder) -> Vec<(String, HookStatus)> {
    recorder
        .progress
        .lock()
        .unwrap()
        .iter()
        .map(|progress| (progress.hook_name.clone(), progress.status))
        .collect()
}

#[test]
fn a_failing_hook_can_be_ignored() {
    let sandbox = sandbox(&[("pre-commit", FAILING_HOOK), ("commit-msg", PASSING_HOOK)]);
    let recorder = Arc::new(Recorder::default());
    commit(&sandbox, &recorder, HookFailureResolution::Ignore).unwrap();
    let failures = recorder.failures.lock().unwrap().clone();
    let [failure] = failures.as_slice() else {
        panic!("expected one failure, got {failures:?}");
    };
    assert_eq!(failure.hook_name, "pre-commit");
    assert!(
        failure
            .terminal_output
            .contains("\u{1b}[31mlint failed\u{1b}[0m")
    );
    assert!(
        failure
            .terminal_output
            .contains("desktop=1 index=set parameters=none")
    );
    assert!(
        failure
            .terminal_output
            .contains("pre-commit hook failed with code 3 after ")
    );
    let output = String::from_utf8_lossy(&recorder.output.lock().unwrap()).into_owned();
    assert!(output.contains("Running pre-commit hook..."), "{output}");
    assert!(
        output.contains("pre-commit hook failure ignored by user"),
        "{output}"
    );
    assert!(output.contains("message checked"), "{output}");
    assert!(output.contains("commit-msg hook done after "), "{output}");
    assert_eq!(
        statuses(&recorder),
        [
            ("pre-commit".to_owned(), HookStatus::Started),
            ("pre-commit".to_owned(), HookStatus::Finished),
            ("commit-msg".to_owned(), HookStatus::Started),
            ("commit-msg".to_owned(), HookStatus::Finished),
        ]
    );
}

#[test]
fn an_aborted_hook_failure_stops_the_commit() {
    let sandbox = sandbox(&[("pre-commit", FAILING_HOOK)]);
    let recorder = Arc::new(Recorder::default());
    let error = commit(&sandbox, &recorder, HookFailureResolution::Abort).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("pre-commit hook failed with code 3"),
        "{error}"
    );
    assert_eq!(
        statuses(&recorder),
        [
            ("pre-commit".to_owned(), HookStatus::Started),
            ("pre-commit".to_owned(), HookStatus::Failed),
        ]
    );
}

#[test]
fn repositories_without_hooks_are_not_intercepted() {
    let sandbox = sandbox(&[]);
    let recorder = Arc::new(Recorder::default());
    commit(&sandbox, &recorder, HookFailureResolution::Abort).unwrap();
    assert_eq!(statuses(&recorder), []);
    let output = String::from_utf8_lossy(&recorder.output.lock().unwrap()).into_owned();
    assert!(output.contains("Start the notes"), "{output}");
}
