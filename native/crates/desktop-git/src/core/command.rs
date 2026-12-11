use std::{
    ffi::{OsStr, OsString},
    path::{Path, PathBuf},
};

use desktop_models::AccountIdentity;

use super::error_kind::GitErrorKind;

const SUCCESS: i32 = 0;

pub type LineListener = Box<dyn FnMut(&str) + Send>;
pub type OutputListener = Box<dyn FnMut(&[u8]) + Send>;

pub struct GitCommand {
    pub(crate) name: &'static str,
    pub(crate) path: PathBuf,
    pub(crate) arguments: Vec<OsString>,
    pub(crate) variables: Vec<(OsString, Option<OsString>)>,
    pub(crate) stdin: Option<Vec<u8>>,
    pub(crate) success_exit_codes: Vec<i32>,
    pub(crate) expected_errors: Vec<GitErrorKind>,
    pub(crate) is_background_task: bool,
    pub(crate) fallback_account: Option<AccountIdentity>,
    pub(crate) on_stderr_line: Option<LineListener>,
    pub(crate) on_output: Option<OutputListener>,
}

impl GitCommand {
    pub fn new(name: &'static str, path: impl AsRef<Path>) -> Self {
        Self {
            name,
            path: path.as_ref().to_path_buf(),
            arguments: Vec::new(),
            variables: Vec::new(),
            stdin: None,
            success_exit_codes: vec![SUCCESS],
            expected_errors: Vec::new(),
            is_background_task: false,
            fallback_account: None,
            on_stderr_line: None,
            on_output: None,
        }
    }

    #[must_use]
    pub fn arg(mut self, argument: impl AsRef<OsStr>) -> Self {
        self.arguments.push(argument.as_ref().to_os_string());
        self
    }

    #[must_use]
    pub fn args<A: AsRef<OsStr>>(mut self, arguments: impl IntoIterator<Item = A>) -> Self {
        self.arguments.extend(
            arguments
                .into_iter()
                .map(|argument| argument.as_ref().to_os_string()),
        );
        self
    }

    #[must_use]
    pub fn env(mut self, key: impl Into<OsString>, value: impl Into<OsString>) -> Self {
        self.variables.push((key.into(), Some(value.into())));
        self
    }

    #[must_use]
    pub fn envs<K: Into<OsString>, V: Into<OsString>>(
        mut self,
        variables: impl IntoIterator<Item = (K, V)>,
    ) -> Self {
        self.variables.extend(
            variables
                .into_iter()
                .map(|(key, value)| (key.into(), Some(value.into()))),
        );
        self
    }

    #[must_use]
    pub fn env_remove(mut self, key: impl Into<OsString>) -> Self {
        self.variables.push((key.into(), None));
        self
    }

    #[must_use]
    pub fn stdin(mut self, input: impl Into<Vec<u8>>) -> Self {
        self.stdin = Some(input.into());
        self
    }

    #[must_use]
    pub fn success_exit_codes(mut self, codes: &[i32]) -> Self {
        self.success_exit_codes = codes.to_vec();
        self
    }

    #[must_use]
    pub fn expected_errors(mut self, errors: &[GitErrorKind]) -> Self {
        self.expected_errors = errors.to_vec();
        self
    }

    #[must_use]
    pub const fn background(mut self) -> Self {
        self.is_background_task = true;
        self
    }

    #[must_use]
    pub fn fallback_account(mut self, account: AccountIdentity) -> Self {
        self.fallback_account = Some(account);
        self
    }

    #[must_use]
    pub fn on_stderr_line(mut self, listener: impl FnMut(&str) + Send + 'static) -> Self {
        self.on_stderr_line = Some(Box::new(listener));
        self
    }

    #[must_use]
    pub fn on_output(mut self, listener: impl FnMut(&[u8]) + Send + 'static) -> Self {
        self.on_output = Some(Box::new(listener));
        self
    }

    pub(crate) fn display_arguments(&self) -> Vec<String> {
        self.arguments
            .iter()
            .map(|argument| argument.to_string_lossy().into_owned())
            .collect()
    }
}
