use std::{fmt, sync::Arc};

use crate::BoxFuture;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HookStatus {
    Started,
    Finished,
    Failed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HookProgress {
    pub hook_name: String,
    pub status: HookStatus,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HookFailure {
    pub hook_name: String,
    pub terminal_output: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HookFailureResolution {
    Abort,
    Ignore,
}

pub type HookProgressListener = Arc<dyn Fn(HookProgress) + Send + Sync>;
pub type HookFailureHandler =
    Arc<dyn Fn(HookFailure) -> BoxFuture<'static, HookFailureResolution> + Send + Sync>;

#[derive(Clone, Default)]
pub struct HookCallbacks {
    pub on_progress: Option<HookProgressListener>,
    pub on_failure: Option<HookFailureHandler>,
}

impl HookCallbacks {
    pub(crate) fn progress(&self, hook_name: &str, status: HookStatus) {
        if let Some(listener) = &self.on_progress {
            listener(HookProgress {
                hook_name: hook_name.to_owned(),
                status,
            });
        }
    }
}

fn same<T: ?Sized>(left: Option<&Arc<T>>, right: Option<&Arc<T>>) -> bool {
    match (left, right) {
        (Some(left), Some(right)) => Arc::ptr_eq(left, right),
        (None, None) => true,
        (Some(_), None) | (None, Some(_)) => false,
    }
}

impl PartialEq for HookCallbacks {
    fn eq(&self, other: &Self) -> bool {
        same(self.on_progress.as_ref(), other.on_progress.as_ref())
            && same(self.on_failure.as_ref(), other.on_failure.as_ref())
    }
}

impl Eq for HookCallbacks {}

impl fmt::Debug for HookCallbacks {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("HookCallbacks")
            .field("has_progress_listener", &self.on_progress.is_some())
            .field("has_failure_handler", &self.on_failure.is_some())
            .finish()
    }
}
