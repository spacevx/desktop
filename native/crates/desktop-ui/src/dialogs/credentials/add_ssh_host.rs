use desktop_git::HostTrust;
use desktop_kit::{DialogDismissal, OkCancelButtonGroup};
use desktop_state::{Popup, SshHostRequest};
use gpui_kit::{
    ClickEvent, Context, FocusHandle, IntoElement, ParentElement, Render, SharedString, Window, div,
};

use crate::dialogs::{DialogShell, PopupDialog, action};

const QUESTION: &str = "Are you sure you want to continue connecting?";

pub(crate) struct AddSshHostDialog {
    shell: DialogShell,
    request: SshHostRequest,
    message: SharedString,
    ok_focus: FocusHandle,
}

impl AddSshHostDialog {
    pub(crate) fn new(popup: Popup, request: SshHostRequest, cx: &mut Context<'_, Self>) -> Self {
        Self {
            shell: DialogShell::new(popup, cx),
            message: request.message().into(),
            request,
            ok_focus: cx.focus_handle(),
        }
    }

    fn answer(&self, trust: HostTrust, cx: &mut Context<'_, Self>) {
        self.request.reply.send(trust);
        self.shell.dismiss(cx);
    }

    fn trust(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) {
        self.answer(HostTrust::Trusted, cx);
    }

    fn reject(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) {
        self.answer(HostTrust::Rejected, cx);
    }
}

impl PopupDialog for AddSshHostDialog {
    fn shell_mut(&mut self) -> &mut DialogShell {
        &mut self.shell
    }

    fn focus_default(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.ok_focus.focus(window, cx);
    }
}

impl Render for AddSshHostDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let footer = OkCancelButtonGroup::new()
            .ok_text("Yes")
            .cancel_text("No")
            .default_focus(&self.ok_focus)
            .on_ok(cx.listener(|this, _: &ClickEvent, window, cx| this.trust(window, cx)))
            .on_cancel(cx.listener(|this, _: &ClickEvent, window, cx| this.reject(window, cx)));
        self.shell
            .dialog("add-ssh-host", "SSH Host")
            .dismissal(DialogDismissal::NotFromBackdrop)
            .on_submit(action(cx, Self::trust))
            .on_dismissed(action(cx, Self::reject))
            .child(div().child(self.message.clone()))
            .child(div().child(QUESTION))
            .footer(footer)
    }
}
