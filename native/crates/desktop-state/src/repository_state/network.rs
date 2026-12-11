use async_channel::Receiver;
use desktop_git::HookCallbacks;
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
        self.start_network_operation(NetworkOperation::Fetch, cx);
    }

    pub fn pull(&mut self, cx: &mut Context<'_, Self>) {
        self.start_network_operation(NetworkOperation::Pull, cx);
    }

    pub fn push(&mut self, cx: &mut Context<'_, Self>) {
        self.start_network_operation(NetworkOperation::Push, cx);
    }

    fn start_network_operation(&mut self, operation: NetworkOperation, cx: &mut Context<'_, Self>) {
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
        let is_aborted = self
            .network_activity
            .take()
            .is_some_and(|activity| activity.operation == NetworkOperation::Push)
            && self.is_push_aborted();
        if let Err(error) = result
            && !is_aborted
        {
            Self::report(error, cx);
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
