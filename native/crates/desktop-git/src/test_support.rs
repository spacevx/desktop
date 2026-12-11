use std::{
    fs,
    future::Future,
    path::{Path, PathBuf},
    sync::OnceLock,
};

use desktop_models::{Repository, RepositoryPath};
use tempfile::TempDir;

use crate::{Git, GitCommand, GitInstallation, GitOutput};

mod remotes;

pub(crate) use remotes::{
    clone_repository, git_text_in, make_commit, remote_named, setup_remote, switch_to,
};

const FIXTURE_GIT_DIRECTORY: &str = "_git";
const GIT_DIRECTORY: &str = ".git";
const DEFAULT_BRANCH: &str = "master";
const IDENTITY: [(&str, &str); 4] = [
    ("GIT_AUTHOR_NAME", "Joe Bloggs"),
    ("GIT_AUTHOR_EMAIL", "joe.bloggs@somewhere.com"),
    ("GIT_COMMITTER_NAME", "Joe Bloggs"),
    ("GIT_COMMITTER_EMAIL", "joe.bloggs@somewhere.com"),
];
const EMPTY_REPOSITORY_CONFIG: &str = "[core]\nrepositoryformatversion = 0\nfilemode = true\nbare = false\nlogallrefupdates = true\nignorecase = false\nprecomposeunicode = true\n";
const DEFAULT_DESCRIPTION: &str =
    "Unnamed repository; edit this file 'description' to name the repository.\n";

pub(crate) struct TestRepository {
    pub(crate) repository: Repository,
    _directory: TempDir,
}

impl TestRepository {
    pub(crate) fn path(&self) -> &Path {
        self.repository.path.as_path()
    }

    pub(crate) fn write(&self, relative: &str, contents: &str) {
        let path = self.path().join(relative);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, contents).unwrap();
    }

    pub(crate) fn git(&self, arguments: &[&str]) -> GitOutput {
        block_on(git().run(GitCommand::new("test", self.path()).args(arguments))).unwrap()
    }

    pub(crate) fn commit_all(&self, message: &str) {
        self.git(&["add", "--all"]);
        self.git(&["commit", "-m", message]);
    }
}

pub(crate) fn block_on<F: Future>(future: F) -> F::Output {
    futures_lite::future::block_on(future)
}

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap()
        .to_path_buf()
}

fn global_config() -> &'static Path {
    static DIRECTORY: OnceLock<TempDir> = OnceLock::new();
    static FILE: OnceLock<PathBuf> = OnceLock::new();
    FILE.get_or_init(|| {
        let directory = DIRECTORY.get_or_init(|| TempDir::new().unwrap());
        let file = directory.path().join("gitconfig");
        fs::write(&file, "").unwrap();
        file
    })
}

fn installation() -> GitInstallation {
    GitInstallation::locate()
        .or_else(|_| GitInstallation::at(workspace_root().join("vendor").join("git")))
        .expect("run `cargo xtask fetch-git` before the Git tests")
}

fn git_with_config_file(config: &Path) -> Git {
    IDENTITY
        .iter()
        .fold(Git::new(installation()), |git, (key, value)| {
            git.with_variable(*key, *value)
        })
        .with_variable("GIT_CONFIG_GLOBAL", config)
}

pub(crate) fn git() -> Git {
    git_with_config_file(global_config())
}

pub(crate) fn git_with_global_config(contents: &str) -> (Git, TempDir) {
    let home = TempDir::new().unwrap();
    let config = home.path().join(".gitconfig");
    fs::write(&config, contents).unwrap();
    let git = git_with_config_file(&config)
        .with_variable("HOME", home.path())
        .with_variable("XDG_CONFIG_HOME", home.path());
    (git, home)
}

pub(crate) fn git_with_ownership_check() -> (Git, TempDir) {
    let (git, home) = git_with_global_config("[safe]\n\tdirectory =\n");
    let git = git
        .with_variable("GIT_CONFIG_NOSYSTEM", "1")
        .with_variable("GIT_TEST_ASSUME_DIFFERENT_OWNER", "1");
    (git, home)
}

fn temporary_repository() -> TestRepository {
    let directory = TempDir::new().unwrap();
    let path = fs::canonicalize(directory.path()).unwrap();
    let path = path
        .to_string_lossy()
        .strip_prefix(r"\\?\")
        .map_or_else(|| path.clone(), PathBuf::from);
    TestRepository {
        repository: Repository::unsaved(RepositoryPath::new(path).unwrap()),
        _directory: directory,
    }
}

pub(crate) fn empty_directory() -> TestRepository {
    temporary_repository()
}

pub(crate) fn empty_repository() -> TestRepository {
    empty_repository_on(DEFAULT_BRANCH)
}

pub(crate) fn empty_repository_on(default_branch: &str) -> TestRepository {
    let repository = temporary_repository();
    let git_directory = repository.path().join(GIT_DIRECTORY);
    for directory in ["objects", "refs/tags", "refs/heads", "info"] {
        fs::create_dir_all(git_directory.join(directory)).unwrap();
    }
    fs::write(
        git_directory.join("HEAD"),
        format!("ref: refs/heads/{default_branch}\n"),
    )
    .unwrap();
    fs::write(git_directory.join("config"), EMPTY_REPOSITORY_CONFIG).unwrap();
    fs::write(git_directory.join("description"), DEFAULT_DESCRIPTION).unwrap();
    repository
}

pub(crate) fn fixture_repository(name: &str) -> TestRepository {
    let fixture = workspace_root()
        .parent()
        .unwrap()
        .join("app/test/fixtures")
        .join(name);
    let repository = temporary_repository();
    copy_fixture(&fixture, repository.path());
    repository
}

fn copy_fixture(source: &Path, destination: &Path) {
    fs::create_dir_all(destination).unwrap();
    for entry in fs::read_dir(source).unwrap() {
        let entry = entry.unwrap();
        let name = entry.file_name();
        let target = if name == FIXTURE_GIT_DIRECTORY {
            destination.join(GIT_DIRECTORY)
        } else {
            destination.join(&name)
        };
        if entry.file_type().unwrap().is_dir() {
            copy_fixture(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

use desktop_models::{
    AppFileStatus, AppFileStatusDetail, ConflictedFileStatus, DiffSelection, InitialSelection,
    UnmergedEntry, UnmergedEntrySummary, WorkingDirectoryFileChange,
};

const CONFLICT_EXIT_CODE: i32 = 1;

impl TestRepository {
    pub(crate) fn git_with_conflicts(&self, arguments: &[&str]) -> GitOutput {
        let command = GitCommand::new("test", self.path())
            .args(arguments)
            .success_exit_codes(&[0, CONFLICT_EXIT_CODE]);
        block_on(git().run(command)).unwrap()
    }

    pub(crate) fn make_commit(&self, entries: &[(&str, Option<&str>)], message: &str) {
        for (path, contents) in entries {
            if let Some(contents) = contents {
                self.write(path, contents);
                self.git(&["add", path]);
            } else {
                self.git(&["rm", path]);
            }
        }
        self.git(&["commit", "-m", message]);
    }

    pub(crate) fn head(&self) -> String {
        let output = self.git(&["rev-parse", "HEAD"]);
        output.stdout_text().trim().to_owned()
    }

    pub(crate) fn status_entries(&self) -> Vec<String> {
        let output = self.git(&["status", "--porcelain", "-z", "--untracked-files=all"]);
        output
            .stdout_text()
            .split('\0')
            .filter(|entry| !entry.is_empty())
            .map(str::to_owned)
            .collect()
    }
}

pub(crate) fn conflicted_repository() -> TestRepository {
    let repository = empty_repository();
    repository.make_commit(&[("foo", Some(""))], "commit");
    repository.git(&["branch", "other-branch"]);
    repository.make_commit(&[("foo", Some("b1"))], "commit");
    repository.git(&["checkout", "other-branch"]);
    repository.make_commit(&[("foo", Some("b2"))], "commit");
    repository.git_with_conflicts(&["merge", "master"]);
    repository
}

pub(crate) fn conflicted_repository_with_multiple_files() -> TestRepository {
    let repository = empty_repository();
    repository.make_commit(&[("foo", Some("b0")), ("bar", Some("b0"))], "commit");
    repository.git(&["branch", "other-branch"]);
    repository.make_commit(
        &[
            ("foo", Some("b1")),
            ("bar", None),
            ("baz", Some("b1")),
            ("cat", Some("b1")),
        ],
        "commit",
    );
    repository.git(&["checkout", "other-branch"]);
    repository.make_commit(
        &[
            ("foo", Some("b2")),
            ("bar", Some("b2")),
            ("baz", Some("b2")),
            ("cat", Some("b2")),
        ],
        "commit",
    );
    repository.write("dog", "touch");
    repository.git_with_conflicts(&["merge", "master"]);
    repository
}

pub(crate) fn file_change(path: &str, detail: AppFileStatusDetail) -> WorkingDirectoryFileChange {
    WorkingDirectoryFileChange::new(
        path.to_owned(),
        AppFileStatus::new(detail),
        DiffSelection::from_initial_selection(InitialSelection::All),
    )
}

pub(crate) fn conflict_with_markers(
    action: UnmergedEntrySummary,
    conflict_marker_count: usize,
) -> AppFileStatusDetail {
    AppFileStatusDetail::Conflicted(ConflictedFileStatus::WithMarkers {
        entry: UnmergedEntry::new(action, None),
        conflict_marker_count,
    })
}

pub(crate) fn manual_conflict(action: UnmergedEntrySummary) -> AppFileStatusDetail {
    AppFileStatusDetail::Conflicted(ConflictedFileStatus::Manual {
        entry: UnmergedEntry::new(action, None),
    })
}

impl TestRepository {
    pub(crate) fn git_allowing(&self, arguments: &[&str], exit_codes: &[i32]) -> GitOutput {
        let mut success_exit_codes = vec![0];
        success_exit_codes.extend_from_slice(exit_codes);
        let command = GitCommand::new("test", self.path())
            .args(arguments)
            .success_exit_codes(&success_exit_codes);
        block_on(git().run(command)).unwrap()
    }

    pub(crate) fn rev_parse(&self, revision: &str) -> String {
        self.git(&["rev-parse", "--verify", revision])
            .stdout_text()
            .trim()
            .to_owned()
    }
}

pub(crate) fn local_fork_of(upstream: &TestRepository) -> TestRepository {
    let fork = temporary_repository();
    let source = upstream.path().to_string_lossy();
    let destination = fork.path().to_string_lossy();
    fork.git(&["clone", "--local", &source, &destination]);
    fork
}

pub(crate) fn clone_of(source: &TestRepository) -> TestRepository {
    let clone = temporary_repository();
    let origin = source.path().to_string_lossy();
    let destination = clone.path().to_string_lossy();
    clone.git(&["clone", &origin, "--", &destination]);
    clone
}

pub(crate) fn two_commit_repository() -> TestRepository {
    let repository = empty_repository();
    repository.write("good-file", "wishes it was great");
    repository.write("great-file", "wishes it was good");
    repository.commit_all("commit");
    repository.write("good-file", "is great");
    repository.write("great-file", "is good");
    repository.commit_all("commit");
    repository
}

pub(crate) fn repository_with_uninitialized_submodule() -> (TestRepository, TestRepository) {
    let repository = two_commit_repository();
    let submodule = two_commit_repository();
    let submodule_path = submodule.path().to_string_lossy();
    repository.git(&["checkout", "-b", "branch-with-submodule"]);
    repository.git(&[
        "-c",
        "protocol.file.allow=always",
        "submodule",
        "add",
        &submodule_path,
        "test-submodule",
    ]);
    repository.git(&["commit", "-m", "Add submodule"]);
    repository.git(&["checkout", "master"]);
    for leftover in [".git/modules/test-submodule", "test-submodule"] {
        let path = repository.path().join(leftover);
        if path.exists() {
            fs::remove_dir_all(path).unwrap();
        }
    }
    (repository, submodule)
}
