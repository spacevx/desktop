use async_channel::Receiver;
use desktop_git::{ForcePush, HookCallbacks};
use desktop_models::{CheckoutProgress, ProgressStep};
use gpui_kit::{AppContext, Context};

use super::{NetworkActivity, RepositoryState};
use crate::{
    NetworkOperation, NetworkRequest, StateError, StrategicCheckout, checkout_with_strategy,
    run_network_operation_with_tags,
};

const NO_REMOTE: &str = "The repository has no remotes.";

impl RepositoryState {
    pub fn fetch(&mut self, cx: &mut Context<'_, Self>) {
        self.start_network_operation(NetworkOperation::Fetch, ForcePush::Never, cx);
    }

    pub fn pull(&mut self, cx: &mut Context<'_, Self>) {
        self.start_network_operation(NetworkOperation::Pull, ForcePush::Never, cx);
    }

    pub fn push(&mut self, cx: &mut Context<'_, Self>) {
        self.start_network_operation(NetworkOperation::Push, ForcePush::Never, cx);
    }

    pub(super) fn start_network_operation(
        &mut self,
        operation: NetworkOperation,
        force: ForcePush,
        cx: &mut Context<'_, Self>,
    ) {
        if self.network_activity.is_some() {
            return;
        }
        let Some(remote) = self.current_remote.clone() else {
            Self::report(StateError::Message(NO_REMOTE.to_owned()), cx);
            return;
        };
        self.network_activity = Some(NetworkActivity {
            operation,
            remote: remote.clone(),
            progress: None,
        });
        cx.notify();
        let hooks = match operation {
            NetworkOperation::Push => self.observe_push(cx),
            NetworkOperation::Fetch | NetworkOperation::Pull => HookCallbacks::default(),
        };
        let request = NetworkRequest {
            operation,
            remote,
            tip: self.tip.clone(),
            hooks,
            tags: Vec::new(),
            force,
        };
        let git = self.services.git.clone();
        let repository = self.repository.clone();
        let storage = self.services.storage.clone();
        let (sender, receiver) = async_channel::unbounded();
        let work = cx.background_spawn(async move {
            run_network_operation_with_tags(&git, &storage, &repository, request, sender).await
        });
        Self::follow_network_progress(receiver, cx);
        cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |this, cx| this.finish_network_operation(result, cx))
                .ok();
        })
        .detach();
    }

    fn follow_network_progress(receiver: Receiver<ProgressStep>, cx: &mut Context<'_, Self>) {
        cx.spawn(async move |this, cx| {
            while let Ok(step) = receiver.recv().await {
                let updated = this.update(cx, |this, cx| {
                    if let Some(activity) = &mut this.network_activity {
                        activity.progress = Some(step);
                        cx.notify();
                    }
                });
                if updated.is_err() {
                    break;
                }
            }
        })
        .detach();
    }

    fn finish_network_operation(
        &mut self,
        result: Result<(), StateError>,
        cx: &mut Context<'_, Self>,
    ) {
        let operation = self
            .network_activity
            .take()
            .map(|activity| activity.operation);
        let is_aborted = operation == Some(NetworkOperation::Push) && self.is_push_aborted();
        if let Err(error) = result
            && !is_aborted
            && !Self::is_pull_stopped_by_rebase_conflicts(operation, &error)
        {
            self.report_network_error(error, cx);
        }
        self.refresh(cx);
        cx.notify();
    }

    pub(super) fn start_checkout(
        &mut self,
        checkout: StrategicCheckout,
        cx: &mut Context<'_, Self>,
    ) {
        if self.checkout_progress.is_some() {
            return;
        }
        self.checkout_progress = Some(CheckoutProgress {
            step: ProgressStep::default(),
            target: checkout.branch.name.as_str().to_owned(),
        });
        cx.notify();
        let git = self.services.git.clone();
        let repository = self.repository.clone();
        let (sender, receiver) = async_channel::unbounded();
        let work = cx.background_spawn(async move {
            checkout_with_strategy(&git, &repository, &checkout, sender).await
        });
        Self::follow_checkout_progress(receiver, cx);
        cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |this, cx| {
                this.checkout_progress = None;
                match result {
                    Ok(()) => this.finish_checkout(cx),
                    Err(error) => Self::report(error, cx),
                }
                this.refresh(cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub(super) fn follow_checkout_progress(
        receiver: Receiver<ProgressStep>,
        cx: &mut Context<'_, Self>,
    ) {
        cx.spawn(async move |this, cx| {
            while let Ok(step) = receiver.recv().await {
                let updated = this.update(cx, |this, cx| {
                    if let Some(progress) = &mut this.checkout_progress {
                        progress.step = step;
                        cx.notify();
                    }
                });
                if updated.is_err() {
                    break;
                }
            }
        })
        .detach();
    }
}
