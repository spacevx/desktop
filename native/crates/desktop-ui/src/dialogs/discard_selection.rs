use desktop_kit::{CheckboxValue, DialogKind, OkAction, OkCancelButtonGroup};
use desktop_state::{AppState, Confirmation, DiscardSelectionRequest, Popup};
use gpui_kit::{
    ClickEvent, Context, FocusHandle, IntoElement, ParentElement, Render, Task, Window, div,
};

use super::{
    DialogShell, PopupDialog,
    discard_changes::{Progress, monospace_path, remember_confirmation, skip_checkbox},
    parts::enabled_when,
};

pub(crate) struct ConfirmDiscardSelectionDialog {
    shell: DialogShell,
    request: DiscardSelectionRequest,
    skip: CheckboxValue,
    progress: Progress,
    cancel_focus: FocusHandle,
    discarding: Option<Task<()>>,
}

impl ConfirmDiscardSelectionDialog {
    pub(crate) fn new(
        popup: Popup,
        request: DiscardSelectionRequest,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        Self {
            shell: DialogShell::new(popup, cx),
            request,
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
        let request = self.request.clone();
        let task = repository.update(cx, |repository, cx| {
            repository.discard_selection(request, cx)
        });
        remember_confirmation(Confirmation::DiscardChanges, self.skip, cx);
        self.progress = Progress::Running;
        cx.notify();
        self.discarding = Some(cx.spawn(async move |this, cx| {
            task.await;
            this.update(cx, |this, cx| this.shell.dismiss(cx)).ok();
        }));
    }
}

impl PopupDialog for ConfirmDiscardSelectionDialog {
    fn shell_mut(&mut self) -> &mut DialogShell {
        &mut self.shell
    }

    fn focus_default(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.cancel_focus.focus(window, cx);
    }
}

impl Render for ConfirmDiscardSelectionDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let availability = enabled_when(self.progress == Progress::Idle);
        let footer = OkCancelButtonGroup::new()
            .action(OkAction::Destructive)
            .ok_text("Discard changes")
            .ok_availability(availability)
            .cancel_availability(availability)
            .default_focus(&self.cancel_focus)
            .on_ok(cx.listener(|this, _: &ClickEvent, _, cx| this.discard(cx)))
            .on_cancel(self.shell.cancellation());
        let checkbox = skip_checkbox(
            "confirm-discard-selection",
            self.skip,
            cx,
            |this: &mut Self, value| this.skip = value,
        );
        self.shell
            .dialog("discard-selection", "Confirm discard changes")
            .kind(DialogKind::Warning)
            .dismissal(super::discard_changes::dismissal_while(self.progress))
            .on_submit(super::action(cx, |this, _, cx| this.discard(cx)))
            .child("Are you sure you want to discard the selected changes to:")
            .child(div().child(monospace_path(&self.request.file.path)))
            .child(checkbox)
            .footer(footer)
    }
}
