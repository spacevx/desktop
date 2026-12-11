use desktop_git::StashEntry;
use desktop_kit::{CheckboxValue, DialogKind, OkAction, OkCancelButtonGroup};
use desktop_models::Branch;
use desktop_state::{
    AppState, Confirmation, OverwriteConfirmation, Popup, UncommittedChangesStrategy,
};
use gpui_kit::{
    ClickEvent, Context, FocusHandle, IntoElement, ParentElement, Render, Task, Window,
};

use super::{
    DialogShell, PopupDialog,
    discard_changes::{Progress, dismissal_while, remember_confirmation, skip_checkbox},
    parts::enabled_when,
};

pub(crate) struct ConfirmDiscardStashDialog {
    shell: DialogShell,
    stash: StashEntry,
    skip: CheckboxValue,
    progress: Progress,
    cancel_focus: FocusHandle,
    discarding: Option<Task<()>>,
}

impl ConfirmDiscardStashDialog {
    pub(crate) fn new(popup: Popup, stash: StashEntry, cx: &mut Context<'_, Self>) -> Self {
        Self {
            shell: DialogShell::new(popup, cx),
            stash,
            skip: CheckboxValue::Off,
            progress: Progress::Idle,
            cancel_focus: cx.focus_handle(),
            discarding: None,
        }
    }

    fn discard(&mut self, cx: &mut Context<'_, Self>) {
        let Some(repository) = AppState::global(cx).read(cx).selected_repository().cloned() else {
            self.shell.dismiss(cx);
            return;
        };
        let task = repository.update(cx, |repository, cx| {
            repository.discard_stash(&self.stash, cx)
        });
        remember_confirmation(Confirmation::DiscardStash, self.skip, cx);
        self.progress = Progress::Running;
        cx.notify();
        self.discarding = Some(cx.spawn(async move |this, cx| {
            task.await;
            this.update(cx, |this, cx| this.shell.dismiss(cx)).ok();
        }));
    }
}

impl PopupDialog for ConfirmDiscardStashDialog {
    fn shell_mut(&mut self) -> &mut DialogShell {
        &mut self.shell
    }

    fn focus_default(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.cancel_focus.focus(window, cx);
    }
}

impl Render for ConfirmDiscardStashDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let availability = enabled_when(self.progress == Progress::Idle);
        let footer = OkCancelButtonGroup::new()
            .action(OkAction::Destructive)
            .ok_text("Discard")
            .ok_availability(availability)
            .cancel_availability(availability)
            .default_focus(&self.cancel_focus)
            .on_ok(cx.listener(|this, _: &ClickEvent, _, cx| this.discard(cx)))
            .on_cancel(self.shell.cancellation());
        let checkbox = skip_checkbox(
            "confirm-discard-stash",
            self.skip,
            cx,
            |this: &mut Self, value| this.skip = value,
        );
        self.shell
            .dialog("discard-stash", "Discard stash?")
            .kind(DialogKind::Warning)
            .dismissal(dismissal_while(self.progress))
            .on_submit(super::action(cx, |this, _, cx| this.discard(cx)))
            .child("Are you sure you want to discard these stashed changes?")
            .child(checkbox)
            .footer(footer)
    }
}

pub(crate) struct ConfirmOverwriteStashDialog {
    shell: DialogShell,
    branch: Option<Branch>,
    progress: Progress,
    cancel_focus: FocusHandle,
    stashing: Option<Task<()>>,
}

impl ConfirmOverwriteStashDialog {
    pub(crate) fn new(popup: Popup, branch: Option<Branch>, cx: &mut Context<'_, Self>) -> Self {
        Self {
            shell: DialogShell::new(popup, cx),
            branch,
            progress: Progress::Idle,
            cancel_focus: cx.focus_handle(),
            stashing: None,
        }
    }

    fn overwrite(&mut self, cx: &mut Context<'_, Self>) {
        let Some(repository) = AppState::global(cx).read(cx).selected_repository().cloned() else {
            self.shell.dismiss(cx);
            return;
        };
        if let Some(branch) = self.branch.clone() {
            let strategy = Some(UncommittedChangesStrategy::StashOnCurrentBranch);
            repository.update(cx, |repository, cx| {
                repository.checkout_branch_with(branch, strategy, cx);
            });
            self.shell.dismiss(cx);
            return;
        }
        let task = repository.update(cx, |repository, cx| {
            repository.stash_all_changes(OverwriteConfirmation::Confirmed, cx)
        });
        self.progress = Progress::Running;
        cx.notify();
        self.stashing = Some(cx.spawn(async move |this, cx| {
            task.await;
            this.update(cx, |this, cx| this.shell.dismiss(cx)).ok();
        }));
    }
}

impl PopupDialog for ConfirmOverwriteStashDialog {
    fn shell_mut(&mut self) -> &mut DialogShell {
        &mut self.shell
    }

    fn focus_default(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.cancel_focus.focus(window, cx);
    }
}

impl Render for ConfirmOverwriteStashDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let availability = enabled_when(self.progress == Progress::Idle);
        let footer = OkCancelButtonGroup::new()
            .action(OkAction::Destructive)
            .ok_text("Overwrite")
            .ok_availability(availability)
            .cancel_availability(availability)
            .default_focus(&self.cancel_focus)
            .on_ok(cx.listener(|this, _: &ClickEvent, _, cx| this.overwrite(cx)))
            .on_cancel(self.shell.cancellation());
        self.shell
            .dialog("overwrite-stash", "Overwrite stash?")
            .kind(DialogKind::Warning)
            .dismissal(dismissal_while(self.progress))
            .on_submit(super::action(cx, |this, _, cx| this.overwrite(cx)))
            .child(
                "Are you sure you want to proceed? This will overwrite your existing stash with \
                 your current changes.",
            )
            .footer(footer)
    }
}
