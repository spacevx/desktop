use std::{borrow::Cow, path::PathBuf};

use super::error_kind::GitErrorKind;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GitOutput {
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
    pub exit_code: i32,
    pub error: Option<GitErrorKind>,
    pub error_description: Option<String>,
    pub path: PathBuf,
}

impl GitOutput {
    pub fn stdout_text(&self) -> Cow<'_, str> {
        String::from_utf8_lossy(&self.stdout)
    }

    pub fn stderr_text(&self) -> Cow<'_, str> {
        String::from_utf8_lossy(&self.stderr)
    }
}
