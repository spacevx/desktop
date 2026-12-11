use std::{
    fmt,
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
};

use async_channel::{Receiver, Sender};
use desktop_git::{
    CommitRequest, Git, GitError, HookCallbacks, HookFailure, HookFailureHandler,
    HookFailureResolution, HookProgress, HookStatus, HookVerification, OutputListener,
    create_commit_with_hooks, format_commit_message,
};
use desktop_models::{CommitContext, Repository, WorkingDirectoryFileChange};

use crate::commit_flags;

const AUTO_GC_HOOK: &str = "pre-auto-gc";

pub fn commit_progress_text(progress: &HookProgress) -> String {
    let name = &progress.hook_name;
    match progress.status {
        HookStatus::Finished if name == AUTO_GC_HOOK => "Optimizing repository\u{2026}".to_owned(),
        HookStatus::Started => format!("{name} hook running\u{2026}"),
        HookStatus::Finished => format!("{name} hook finished"),
        HookStatus::Failed => format!("{name} hook failed"),
    }
}

#[derive(Clone, Default)]
pub struct HookFailureReply(Arc<Mutex<Option<Sender<HookFailureResolution>>>>);

impl HookFailureReply {
    fn new(sender: Sender<HookFailureResolution>) -> Self {
        Self(Arc::new(Mutex::new(Some(sender))))
    }

    pub fn resolve(&self, resolution: HookFailureResolution) {
        let sender = self.0.lock().unwrap_or_else(PoisonError::into_inner).take();
        if let Some(sender) = sender {
            let _closed = sender.try_send(resolution);
        }
    }
}

impl PartialEq for HookFailureReply {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for HookFailureReply {}

impl fmt::Debug for HookFailureReply {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("HookFailureReply")
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HookFailedRequest {
    pub hook_name: String,
    pub terminal_output: String,
    pub reply: HookFailureReply,
}

impl HookFailedRequest {
    pub fn title(&self) -> String {
        format!("{} failed", self.hook_name)
    }

    pub fn message(&self) -> String {
        format!(
            "The {} hook failed. What would you like to do?",
            self.hook_name
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum HookEvent {
    Progress(HookProgress),
    Failure(HookFailedRequest),
    Output(Vec<u8>),
}

pub(crate) struct CommitObserver {
    pub(crate) callbacks: HookCallbacks,
    pub(crate) on_output: OutputListener,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct AbortFlag(Arc<AtomicBool>);

impl AbortFlag {
    pub(crate) fn is_aborted(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }

    fn abort(&self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

async fn ask(
    events: Sender<HookEvent>,
    failure: HookFailure,
    aborted: AbortFlag,
) -> HookFailureResolution {
    let (sender, receiver) = async_channel::bounded(1);
    let request = HookFailedRequest {
        hook_name: failure.hook_name,
        terminal_output: failure.terminal_output,
        reply: HookFailureReply::new(sender),
    };
    let resolution = if events.send(HookEvent::Failure(request)).await.is_ok() {
        receiver
            .recv()
            .await
            .unwrap_or(HookFailureResolution::Abort)
    } else {
        HookFailureResolution::Abort
    };
    if resolution == HookFailureResolution::Abort {
        aborted.abort();
    }
    resolution
}

fn failure_handler(events: Sender<HookEvent>, aborted: &AbortFlag) -> HookFailureHandler {
    let aborted = aborted.clone();
    Arc::new(move |failure| Box::pin(ask(events.clone(), failure, aborted.clone())))
}

pub(crate) fn commit_observer(aborted: &AbortFlag) -> (CommitObserver, Receiver<HookEvent>) {
    let (sender, receiver) = async_channel::unbounded();
    let progress = sender.clone();
    let callbacks = HookCallbacks {
        on_progress: Some(Arc::new(move |event| {
            let _closed = progress.try_send(HookEvent::Progress(event));
        })),
        on_failure: Some(failure_handler(sender.clone(), aborted)),
    };
    let on_output: OutputListener = Box::new(move |chunk: &[u8]| {
        let _closed = sender.try_send(HookEvent::Output(chunk.to_vec()));
    });
    (
        CommitObserver {
            callbacks,
            on_output,
        },
        receiver,
    )
}

pub(crate) fn push_observer(aborted: &AbortFlag) -> (HookCallbacks, Receiver<HookEvent>) {
    let (sender, receiver) = async_channel::unbounded();
    let callbacks = HookCallbacks {
        on_progress: None,
        on_failure: Some(failure_handler(sender, aborted)),
    };
    (callbacks, receiver)
}

pub(crate) struct CommitJob<'a> {
    pub(crate) context: &'a CommitContext,
    pub(crate) files: &'a [WorkingDirectoryFileChange],
    pub(crate) hooks: HookVerification,
}

pub(crate) async fn commit_changes_observed(
    git: &Git,
    repository: &Repository,
    job: CommitJob<'_>,
    observer: CommitObserver,
) -> Result<String, GitError> {
    let message = format_commit_message(git, repository, job.context).await?;
    let flags = commit_flags(job.context, job.hooks);
    let request = CommitRequest {
        message: &message,
        files: job.files,
        flags: &flags,
    };
    create_commit_with_hooks(
        git,
        repository,
        &request,
        &observer.callbacks,
        Some(observer.on_output),
    )
    .await
}

#[cfg(test)]
mod tests {
    use desktop_git::{HookFailure, HookFailureResolution, HookProgress, HookStatus};
    use futures_lite::future::block_on;

    use super::{AbortFlag, HookEvent, commit_observer, commit_progress_text};

    fn progress(name: &str, status: HookStatus) -> HookProgress {
        HookProgress {
            hook_name: name.to_owned(),
            status,
        }
    }

    #[test]
    fn describes_the_hook_progress() {
        assert_eq!(
            commit_progress_text(&progress("pre-commit", HookStatus::Started)),
            "pre-commit hook running\u{2026}"
        );
        assert_eq!(
            commit_progress_text(&progress("pre-commit", HookStatus::Finished)),
            "pre-commit hook finished"
        );
        assert_eq!(
            commit_progress_text(&progress("commit-msg", HookStatus::Failed)),
            "commit-msg hook failed"
        );
        assert_eq!(
            commit_progress_text(&progress("pre-auto-gc", HookStatus::Finished)),
            "Optimizing repository\u{2026}"
        );
        assert_eq!(
            commit_progress_text(&progress("pre-auto-gc", HookStatus::Started)),
            "pre-auto-gc hook running\u{2026}"
        );
    }

    fn failure() -> HookFailure {
        HookFailure {
            hook_name: "pre-commit".to_owned(),
            terminal_output: "lint failed\n".to_owned(),
        }
    }

    #[test]
    fn forwards_progress_output_and_failure_answers() {
        let aborted = AbortFlag::default();
        let (mut observer, events) = commit_observer(&aborted);
        (observer.callbacks.on_progress.as_ref().unwrap())(progress(
            "pre-commit",
            HookStatus::Started,
        ));
        (observer.on_output)(b"Running pre-commit hook...\n");
        assert_eq!(
            events.try_recv().unwrap(),
            HookEvent::Progress(progress("pre-commit", HookStatus::Started))
        );
        assert_eq!(
            events.try_recv().unwrap(),
            HookEvent::Output(b"Running pre-commit hook...\n".to_vec())
        );
        let handler = observer.callbacks.on_failure.clone().unwrap();
        let answer = std::thread::spawn(move || {
            let HookEvent::Failure(request) = block_on(events.recv()).unwrap() else {
                panic!("expected a failure");
            };
            assert_eq!(request.title(), "pre-commit failed");
            request.reply.resolve(HookFailureResolution::Ignore);
        });
        assert_eq!(block_on(handler(failure())), HookFailureResolution::Ignore);
        answer.join().unwrap();
        assert!(!aborted.is_aborted());
    }

    #[test]
    fn an_unanswered_failure_aborts() {
        let aborted = AbortFlag::default();
        let (observer, events) = commit_observer(&aborted);
        let handler = observer.callbacks.on_failure.clone().unwrap();
        let dropper = std::thread::spawn(move || {
            drop(block_on(events.recv()).unwrap());
        });
        assert_eq!(block_on(handler(failure())), HookFailureResolution::Abort);
        dropper.join().unwrap();
        assert!(aborted.is_aborted());
    }
}
