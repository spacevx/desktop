use std::path::{Path, PathBuf};

use crate::GitError;

const DIRECTORY_VARIABLE: &str = "LOCAL_GIT_DIRECTORY";
const BUNDLED_DIRECTORY: &str = "git";
const RUNTIME_DIRECTORY: &str = "ucrt64";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GitInstallation {
    root: PathBuf,
}

impl GitInstallation {
    pub fn at(root: impl Into<PathBuf>) -> Result<Self, GitError> {
        let installation = Self { root: root.into() };
        if installation.binary().is_file() {
            Ok(installation)
        } else {
            Err(GitError::MissingInstallation(installation.root))
        }
    }

    pub fn locate() -> Result<Self, GitError> {
        if let Some(directory) = std::env::var_os(DIRECTORY_VARIABLE) {
            return Self::at(PathBuf::from(directory));
        }
        let executable = std::env::current_exe().map_err(|source| GitError::Io {
            context: "locating the application",
            source,
        })?;
        let directory = executable.parent().unwrap_or(Path::new("."));
        Self::at(directory.join(BUNDLED_DIRECTORY))
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn binary(&self) -> PathBuf {
        self.root.join("cmd").join("git.exe")
    }

    pub fn exec_path(&self) -> PathBuf {
        self.runtime().join("libexec").join("git-core")
    }

    pub(crate) fn search_path(&self) -> [PathBuf; 2] {
        let runtime = self.runtime();
        [runtime.join("bin"), runtime.join("usr").join("bin")]
    }

    fn runtime(&self) -> PathBuf {
        self.root.join(RUNTIME_DIRECTORY)
    }
}
