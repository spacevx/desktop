use std::{
    fs,
    path::{Path, PathBuf},
};

use desktop_git::{Git, GitCommand, GitInstallation, GitOutput};
use desktop_models::{Repository, RepositoryPath};
use futures_lite::future::block_on;
use tempfile::TempDir;

const IDENTITY: [(&str, &str); 4] = [
    ("GIT_AUTHOR_NAME", "Test Author"),
    ("GIT_AUTHOR_EMAIL", "author@example.com"),
    ("GIT_COMMITTER_NAME", "Test Author"),
    ("GIT_COMMITTER_EMAIL", "author@example.com"),
];

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap()
        .to_path_buf()
}

fn installation() -> GitInstallation {
    GitInstallation::locate()
        .or_else(|_| GitInstallation::at(workspace_root().join("vendor").join("git")))
        .expect("run `cargo xtask fetch-git` before the Git tests")
}

pub(crate) struct TestRepository {
    pub(crate) repository: Repository,
    pub(crate) git: Git,
    _directory: TempDir,
}

impl TestRepository {
    pub(crate) fn empty() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let home = directory.path().join("home");
        let work = dunce_path(&directory.path().join("work"));
        fs::create_dir_all(&home).unwrap();
        fs::create_dir_all(&work).unwrap();
        let config = home.join("gitconfig");
        fs::write(&config, "").unwrap();
        let git = IDENTITY
            .iter()
            .fold(Git::new(installation()), |git, (key, value)| {
                git.with_variable(*key, *value)
            })
            .with_variable("GIT_CONFIG_GLOBAL", &config)
            .with_variable("GIT_CONFIG_NOSYSTEM", "1");
        let repository = Repository::unsaved(RepositoryPath::new(work).unwrap());
        let test = Self {
            repository,
            git,
            _directory: directory,
        };
        test.run(&["init", "-b", "main"]);
        test
    }

    pub(crate) fn path(&self) -> &Path {
        self.repository.path.as_path()
    }

    pub(crate) fn run(&self, arguments: &[&str]) -> GitOutput {
        let command = GitCommand::new("test", self.path()).args(arguments);
        block_on(self.git.run(command)).unwrap()
    }

    pub(crate) fn write(&self, relative: &str, contents: &str) {
        let path = self.path().join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, contents).unwrap();
    }

    pub(crate) fn commit_all(&self, message: &str) {
        self.run(&["add", "--all"]);
        self.run(&["commit", "-m", message]);
    }
}

fn dunce_path(path: &Path) -> PathBuf {
    fs::create_dir_all(path).unwrap();
    dunce::canonicalize(path).unwrap()
}
