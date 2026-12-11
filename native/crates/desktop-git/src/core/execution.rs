use std::{ffi::OsString, future::Future, path::Path, pin::Pin};

use super::{error::GitError, error_kind::GitErrorKind};

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

#[derive(Clone, Copy, Debug)]
pub struct ExecutionRequest<'a> {
    pub name: &'a str,
    pub path: &'a Path,
    pub is_background_task: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExecutionOutcome {
    pub exit_code: Option<i32>,
    pub error: Option<GitErrorKind>,
}

pub trait ExecutionEnvironment: Send + Sync {
    fn begin(&self, request: &ExecutionRequest<'_>) -> Result<Box<dyn ExecutionSession>, GitError>;
}

pub trait ExecutionSession: Send {
    fn variables(&self) -> Vec<(OsString, OsString)>;

    fn finish(self: Box<Self>, outcome: ExecutionOutcome) -> BoxFuture<'static, ()>;
}
