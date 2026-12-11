use std::{io, path::PathBuf};

use uuid::Uuid;

use crate::GitError;

const FILE_PREFIX: &str = "github-desktop-";
const WINDOWS_SEPARATOR: char = '\\';
const SHELL_SEPARATOR: &str = "/";

pub(super) struct TemporaryFile(PathBuf);

const fn io_error(source: io::Error) -> GitError {
    GitError::Io {
        context: "could not write the interactive rebase file",
        source,
    }
}

impl TemporaryFile {
    pub(super) async fn create(name: &str, contents: &str) -> Result<Self, GitError> {
        let simple = Uuid::new_v4().simple().to_string();
        let path = std::env::temp_dir().join(format!("{FILE_PREFIX}{name}-{simple}"));
        async_fs::write(&path, contents).await.map_err(io_error)?;
        Ok(Self(path))
    }

    pub(super) fn shell_path(&self) -> String {
        self.0
            .to_string_lossy()
            .replace(WINDOWS_SEPARATOR, SHELL_SEPARATOR)
    }
}

impl Drop for TemporaryFile {
    fn drop(&mut self) {
        if let Err(error) = std::fs::remove_file(&self.0) {
            log::warn!("could not remove {}: {error}", self.0.display());
        }
    }
}
