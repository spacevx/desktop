use async_channel::Receiver;
use desktop_models::MultiCommitOperationProgress;
use gpui_kit::Context;

use super::RepositoryState;

impl RepositoryState {
    pub const fn operation_progress(&self) -> Option<&MultiCommitOperationProgress> {
        self.operation.progress.as_ref()
    }

    pub fn set_operation_progress(
        &mut self,
        progress: MultiCommitOperationProgress,
        cx: &mut Context<'_, Self>,
    ) {
        if self.operation.state.is_some() {
            self.operation.progress = Some(progress);
            cx.notify();
        }
    }

    pub(super) fn follow_operation_progress(
        receiver: Receiver<MultiCommitOperationProgress>,
        cx: &mut Context<'_, Self>,
    ) {
        cx.spawn(async move |this, cx| {
            while let Ok(progress) = receiver.recv().await {
                let updated = this.update(cx, |this, cx| {
                    this.set_operation_progress(progress, cx);
                });
                if updated.is_err() {
                    break;
                }
            }
        })
        .detach();
    }
}
