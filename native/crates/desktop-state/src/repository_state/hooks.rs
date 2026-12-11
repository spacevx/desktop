use async_channel::Receiver;
use desktop_git::{HookCallbacks, HookProgress};
use gpui_kit::{AppContext, Context, Entity, Task};

use super::{RepositoryEvent, RepositoryState};
use crate::{
    Popup, TerminalOutput,
    hook_events::{AbortFlag, CommitObserver, HookEvent, commit_observer, push_observer},
};

#[derive(Default)]
pub(super) struct HookSlot {
    progress: Option<HookProgress>,
    commit_output: Option<Entity<TerminalOutput>>,
    aborted: AbortFlag,
    events: Option<Task<()>>,
    push_aborted: AbortFlag,
}

impl RepositoryState {
    pub const fn hook_progress(&self) -> Option<&HookProgress> {
        self.hooks.progress.as_ref()
    }

    pub const fn commit_output(&self) -> Option<&Entity<TerminalOutput>> {
        self.hooks.commit_output.as_ref()
    }

    pub fn show_commit_progress(&mut self, cx: &mut Context<'_, Self>) {
        if let Some(output) = self.hooks.commit_output.clone() {
            cx.emit(RepositoryEvent::ShowPopup(Box::new(Popup::CommitProgress(
                output,
            ))));
        }
    }

    pub(super) fn observe_commit(&mut self, cx: &mut Context<'_, Self>) -> CommitObserver {
        let aborted = AbortFlag::default();
        let (observer, events) = commit_observer(&aborted);
        let output = cx.new(|_| TerminalOutput::default());
        self.hooks.progress = None;
        self.hooks.commit_output = Some(output.clone());
        self.hooks.aborted = aborted;
        self.hooks.events = Some(Self::forward_hook_events(events, Some(output), cx));
        observer
    }

    pub(super) fn observe_push(&mut self, cx: &mut Context<'_, Self>) -> HookCallbacks {
        let aborted = AbortFlag::default();
        let (callbacks, events) = push_observer(&aborted);
        self.hooks.push_aborted = aborted;
        Self::forward_hook_events(events, None, cx).detach();
        callbacks
    }

    pub(super) fn is_push_aborted(&self) -> bool {
        self.hooks.push_aborted.is_aborted()
    }

    fn forward_hook_events(
        events: Receiver<HookEvent>,
        output: Option<Entity<TerminalOutput>>,
        cx: &mut Context<'_, Self>,
    ) -> Task<()> {
        cx.spawn(async move |this, cx| {
            while let Ok(event) = events.recv().await {
                let applied = this.update(cx, |this, cx| match event {
                    HookEvent::Progress(progress) => {
                        this.hooks.progress = Some(progress);
                        cx.notify();
                    }
                    HookEvent::Failure(request) => {
                        cx.emit(RepositoryEvent::ShowPopup(Box::new(Popup::HookFailed(
                            Box::new(request),
                        ))));
                    }
                    HookEvent::Output(chunk) => {
                        if let Some(output) = &output {
                            output.update(cx, |output, cx| output.append(chunk, cx));
                        }
                    }
                });
                if applied.is_err() {
                    break;
                }
            }
        })
    }

    pub(super) fn end_commit_observation(&mut self) -> bool {
        let is_aborted = self.hooks.aborted.is_aborted();
        self.hooks.progress = None;
        self.hooks.commit_output = None;
        if let Some(events) = self.hooks.events.take() {
            events.detach();
        }
        is_aborted
    }
}
