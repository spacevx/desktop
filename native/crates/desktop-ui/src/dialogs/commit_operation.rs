use desktop_kit::{CheckboxValue, DialogDismissal, DialogKind, OkCancelButtonGroup};
use desktop_models::Commit;
use desktop_state::{
    AppState, CommitPopup, Confirmation, ForcePushOperation, Popup, RepositoryState,
};
use gpui_kit::{
    ClickEvent, Context, Entity, FocusHandle, IntoElement, ParentElement, Render, Task, Window,
};

use super::{
    DialogShell, PopupDialog,
    commit_operation_text::{CommitDialogText, dialog_text},
    discard_changes::{Progress, dismissal_while, remember_confirmation, skip_checkbox},
    parts::enabled_when,
};

pub(crate) struct CommitOperationDialog {
    shell: DialogShell,
    popup: CommitPopup,
    text: CommitDialogText,
    skip: CheckboxValue,
    progress: Progress,
    default_focus: FocusHandle,
    running: Option<Task<()>>,
}

impl CommitOperationDialog {
    pub(crate) fn new(shown: Popup, popup: CommitPopup, cx: &mut Context<'_, Self>) -> Self {
        Self {
            shell: DialogShell::new(shown, cx),
            text: dialog_text(&popup),
            popup,
            skip: CheckboxValue::Off,
            progress: Progress::Idle,
            default_focus: cx.focus_handle(),
            running: None,
        }
    }

    fn start(
        &self,
        repository: &Entity<RepositoryState>,
        cx: &mut Context<'_, Self>,
    ) -> Option<Task<()>> {
        repository.update(cx, |repository, cx| match &self.popup {
            CommitPopup::WarnLocalChangesBeforeUndo { commit, .. } => {
                Some(repository.undo_commit(Commit::clone(commit), cx))
            }
            CommitPopup::WarningBeforeReset { commit } => {
                Some(repository.reset_to_commit(Commit::clone(commit), cx))
            }
            CommitPopup::ConfirmCheckoutCommit { commit } => {
                Some(repository.checkout_commit(commit.clone(), cx))
            }
            CommitPopup::WarnForcePush(ForcePushOperation::Amend(commit)) => {
                repository.start_amending(Commit::clone(commit), cx);
                None
            }
        })
    }

    fn submit(&mut self, cx: &mut Context<'_, Self>) {
        if self.progress == Progress::Running {
            return;
        }
        let Some(repository) = AppState::global(cx).read(cx).selected_repository().cloned() else {
            self.shell.dismiss(cx);
            return;
        };
        if let Some(confirmation) = self.text.confirmation {
            remember_confirmation(confirmation, self.skip, cx);
        }
        let Some(task) = self.start(&repository, cx) else {
            self.shell.dismiss(cx);
            return;
        };
        self.progress = Progress::Running;
        cx.notify();
        self.running = Some(cx.spawn(async move |this, cx| {
            task.await;
            this.update(cx, |this, cx| this.shell.dismiss(cx)).ok();
        }));
    }

    fn dismissal(&self) -> DialogDismissal {
        match (self.progress, &self.popup) {
            (Progress::Idle, CommitPopup::WarnForcePush(_)) => DialogDismissal::NotFromBackdrop,
            (
                Progress::Idle,
                CommitPopup::WarnLocalChangesBeforeUndo { .. }
                | CommitPopup::WarningBeforeReset { .. }
                | CommitPopup::ConfirmCheckoutCommit { .. },
            )
            | (Progress::Running, _) => dismissal_while(self.progress),
        }
    }
}

impl PopupDialog for CommitOperationDialog {
    fn shell_mut(&mut self) -> &mut DialogShell {
        &mut self.shell
    }

    fn focus_default(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.default_focus.focus(window, cx);
    }
}

fn confirmation_id(confirmation: Confirmation) -> &'static str {
    match confirmation {
        Confirmation::UndoCommit => "confirm-undo-commit",
        Confirmation::CheckoutCommit => "confirm-checkout-commit",
        Confirmation::ForcePush => "confirm-force-push",
        Confirmation::DiscardChanges
        | Confirmation::DiscardChangesPermanently
        | Confirmation::DiscardStash => "confirm-commit-operation",
    }
}

impl Render for CommitOperationDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let availability = enabled_when(self.progress == Progress::Idle);
        let text = &self.text;
        let footer = OkCancelButtonGroup::new()
            .action(text.action)
            .ok_text(text.ok_text)
            .ok_availability(availability)
            .cancel_availability(availability)
            .default_focus(&self.default_focus)
            .on_ok(cx.listener(|this, _: &ClickEvent, _, cx| this.submit(cx)))
            .on_cancel(self.shell.cancellation());
        let checkbox = text.confirmation.map(|confirmation| {
            skip_checkbox(
                confirmation_id(confirmation),
                self.skip,
                cx,
                |this: &mut Self, value| this.skip = value,
            )
        });
        self.shell
            .dialog(text.id, text.title)
            .kind(DialogKind::Warning)
            .dismissal(self.dismissal())
            .on_submit(super::action(cx, |this, _, cx| this.submit(cx)))
            .children(text.paragraphs.iter().copied())
            .children(checkbox)
            .footer(footer)
    }
}
