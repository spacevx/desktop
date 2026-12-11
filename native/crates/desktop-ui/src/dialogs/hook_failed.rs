use desktop_git::HookFailureResolution;
use desktop_kit::{
    DialogKind, OkAction, OkCancelButtonGroup,
    tokens::hooks::{HOOK_DIALOG_MAXIMUM_WIDTH, HOOK_FAILED_TERMINAL_ROWS, TERMINAL_COLUMNS},
};
use desktop_state::{HookFailedRequest, Popup};
use gpui_kit::{
    App, AppContext, ClickEvent, Context, Entity, FocusHandle, IntoElement, ParentElement, Render,
    SharedString, Window, div,
};

use super::{DialogShell, PopupDialog};
use crate::terminal::TerminalView;

const IGNORE: &str = "Ignore and Continue";
const ABORT: &str = "Abort";

pub(crate) struct HookFailedDialog {
    shell: DialogShell,
    request: HookFailedRequest,
    title: SharedString,
    message: SharedString,
    terminal: Entity<TerminalView>,
    cancel_focus: FocusHandle,
}

impl HookFailedDialog {
    pub(crate) fn new(
        popup: Popup,
        request: HookFailedRequest,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let terminal =
            cx.new(|cx| TerminalView::new(HOOK_FAILED_TERMINAL_ROWS, TERMINAL_COLUMNS, cx));
        let output = request.terminal_output.clone();
        terminal.update(cx, |terminal, cx| terminal.write(output.as_bytes(), cx));
        Self {
            shell: DialogShell::new(popup, cx),
            title: request.title().into(),
            message: request.message().into(),
            request,
            terminal,
            cancel_focus: cx.focus_handle(),
        }
    }

    fn resolve(&self, resolution: HookFailureResolution, cx: &mut App) {
        self.request.reply.resolve(resolution);
        self.shell.dismiss(cx);
    }

    fn ignore(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) {
        self.resolve(HookFailureResolution::Ignore, cx);
    }

    fn abort(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) {
        self.resolve(HookFailureResolution::Abort, cx);
    }
}

impl PopupDialog for HookFailedDialog {
    fn shell_mut(&mut self) -> &mut DialogShell {
        &mut self.shell
    }

    fn focus_default(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.cancel_focus.focus(window, cx);
    }
}

impl Render for HookFailedDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let footer = OkCancelButtonGroup::new()
            .action(OkAction::Destructive)
            .ok_text(IGNORE)
            .cancel_text(ABORT)
            .default_focus(&self.cancel_focus)
            .on_ok(cx.listener(|this, _: &ClickEvent, window, cx| this.ignore(window, cx)))
            .on_cancel(cx.listener(|this, _: &ClickEvent, window, cx| this.abort(window, cx)));
        self.shell
            .dialog("hook-failed-dialog", self.title.clone())
            .kind(DialogKind::Warning)
            .maximum_width(HOOK_DIALOG_MAXIMUM_WIDTH)
            .on_submit(super::action(cx, Self::ignore))
            .on_dismissed(super::action(cx, Self::abort))
            .child(div().child(self.message.clone()))
            .child(self.terminal.clone())
            .footer(footer)
    }
}
