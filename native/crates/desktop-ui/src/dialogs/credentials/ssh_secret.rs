use desktop_git::SecretRetention;
use desktop_kit::{Checkbox, CheckboxValue, DialogDismissal, OkCancelButtonGroup, PasswordTextBox};
use desktop_state::{Popup, SshSecretRequest};
use gpui_kit::{
    AppContext, ClickEvent, Context, Entity, IntoElement, ParentElement, Render, Window,
    base::input::InputState,
};

use crate::dialogs::{DialogShell, PopupDialog, action, parts::enabled_when};

pub(crate) struct SshSecretDialog {
    shell: DialogShell,
    request: SshSecretRequest,
    secret: Entity<InputState>,
    remember: CheckboxValue,
}

impl SshSecretDialog {
    pub(crate) fn new(
        popup: Popup,
        request: SshSecretRequest,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let secret = cx.new(|cx| InputState::new(window, cx).masked(true));
        cx.observe(&secret, |_, _, cx| cx.notify()).detach();
        Self {
            shell: DialogShell::new(popup, cx),
            request,
            secret,
            remember: CheckboxValue::Off,
        }
    }

    fn value(&self, cx: &Context<'_, Self>) -> String {
        self.secret.read(cx).value().to_string()
    }

    fn submit(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) {
        let secret = self.value(cx);
        if secret.is_empty() {
            return;
        }
        let retention = match self.remember {
            CheckboxValue::On => SecretRetention::Remember,
            CheckboxValue::Off | CheckboxValue::Mixed => SecretRetention::Forget,
        };
        self.request.submit(secret, retention);
        self.shell.dismiss(cx);
    }

    fn cancel(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) {
        self.request.cancel();
        self.shell.dismiss(cx);
    }
}

impl PopupDialog for SshSecretDialog {
    fn shell_mut(&mut self) -> &mut DialogShell {
        &mut self.shell
    }

    fn focus_default(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.secret
            .update(cx, |secret, cx| secret.focus(window, cx));
    }
}

impl Render for SshSecretDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let kind = &self.request.kind;
        let footer = OkCancelButtonGroup::new()
            .ok_availability(enabled_when(!self.value(cx).is_empty()))
            .on_ok(cx.listener(|this, _: &ClickEvent, window, cx| this.submit(window, cx)))
            .on_cancel(cx.listener(|this, _: &ClickEvent, window, cx| this.cancel(window, cx)));
        let dialog = cx.weak_entity();
        let remember = Checkbox::new("ssh-secret-remember", kind.remember_label())
            .value(self.remember)
            .on_change(move |value, _window, cx| {
                dialog
                    .update(cx, |this, cx| {
                        this.remember = value;
                        cx.notify();
                    })
                    .ok();
            });
        self.shell
            .dialog(kind.dialog_id(), kind.title())
            .dismissal(DialogDismissal::NotFromBackdrop)
            .on_submit(action(cx, Self::submit))
            .on_dismissed(action(cx, Self::cancel))
            .child(PasswordTextBox::new("ssh-secret", &self.secret).label(kind.label()))
            .child(remember)
            .footer(footer)
    }
}
