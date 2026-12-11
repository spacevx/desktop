use desktop_kit::{Checkbox, CheckboxValue, DialogDismissal, DialogKind, OkCancelButtonGroup};
use desktop_state::{
    AppState, Confirmation, MultiCommitOperationKind, MultiCommitOperationState, Popup,
    RepositoryState,
};
use gpui_kit::{
    App, ClickEvent, Context, Entity, FocusHandle, IntoElement, ParentElement, Render,
    SharedString, Styled, Window, div,
};

use crate::dialogs::{DialogShell, PopupDialog, action};

const DO_NOT_SHOW_AGAIN: &str = "Do not show this message again";

pub(crate) struct WarnForcePushDialog {
    shell: DialogShell,
    repository: Entity<RepositoryState>,
    kind: MultiCommitOperationKind,
    confirmation: CheckboxValue,
    default_focus: FocusHandle,
}

fn kind_of(repository: &Entity<RepositoryState>, cx: &App) -> MultiCommitOperationKind {
    repository.read(cx).multi_commit_operation().map_or(
        MultiCommitOperationKind::Rebase,
        MultiCommitOperationState::kind,
    )
}

impl WarnForcePushDialog {
    pub(crate) fn new(
        popup: Popup,
        repository: Entity<RepositoryState>,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        Self {
            shell: DialogShell::new(popup, cx),
            kind: kind_of(&repository, cx),
            repository,
            confirmation: CheckboxValue::Off,
            default_focus: cx.focus_handle(),
        }
    }

    fn begin(&mut self, cx: &mut Context<'_, Self>) {
        let is_asking = self.confirmation != CheckboxValue::On;
        AppState::global(cx).update(cx, |state, cx| {
            state.set_confirmation(Confirmation::ForcePush, is_asking, cx);
        });
        self.repository.update(
            cx,
            RepositoryState::begin_operation_after_force_push_warning,
        );
    }

    fn cancel(&mut self, cx: &mut Context<'_, Self>) {
        self.repository
            .update(cx, RepositoryState::end_operation_flow);
    }

    fn toggle(&mut self, cx: &mut Context<'_, Self>) {
        self.confirmation = match self.confirmation {
            CheckboxValue::On => CheckboxValue::Off,
            CheckboxValue::Off | CheckboxValue::Mixed => CheckboxValue::On,
        };
        cx.notify();
    }
}

impl PopupDialog for WarnForcePushDialog {
    fn shell_mut(&mut self) -> &mut DialogShell {
        &mut self.shell
    }

    fn focus_default(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.default_focus.focus(window, cx);
    }
}

impl Render for WarnForcePushDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let operation = self.kind.label();
        let lowercase = operation.to_lowercase();
        let entity = cx.weak_entity();
        let checkbox = Checkbox::new("warn-force-push-do-not-show-again", DO_NOT_SHOW_AGAIN)
            .value(self.confirmation)
            .on_change(move |_value, _window, cx| {
                entity.update(cx, WarnForcePushDialog::toggle).ok();
            });
        let footer = OkCancelButtonGroup::new()
            .ok_text(format!("Begin {lowercase}"))
            .default_focus(&self.default_focus)
            .on_ok(cx.listener(|this, _: &ClickEvent, _, cx| this.begin(cx)))
            .on_cancel(cx.listener(|this, _: &ClickEvent, _, cx| this.cancel(cx)));
        let message = format!(
            "At the end of the {lowercase} flow, GitHub Desktop will enable you to force push the branch to update the upstream branch. Force pushing will alter the history on the remote and potentially cause problems for others collaborating on this branch."
        );
        self.shell
            .dialog(
                "warn-force-push",
                format!("{operation} will require force push"),
            )
            .kind(DialogKind::Warning)
            .dismissal(DialogDismissal::NotFromBackdrop)
            .on_submit(action(cx, |this, _, cx| this.begin(cx)))
            .on_dismissed(action(cx, |this, _, cx| this.cancel(cx)))
            .child(div().child(SharedString::from(format!(
                "Are you sure you want to {lowercase}?"
            ))))
            .child(div().child(SharedString::from(message)))
            .child(div().flex().child(checkbox))
            .footer(footer)
    }
}
