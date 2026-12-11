use desktop_kit::{
    CancelButton, OkCancelButtonGroup,
    tokens::hooks::{COMMIT_PROGRESS_TERMINAL_ROWS, HOOK_DIALOG_MAXIMUM_WIDTH, TERMINAL_COLUMNS},
};
use desktop_state::{Popup, TerminalChunk, TerminalOutput};
use gpui_kit::{
    AppContext, Context, Entity, FocusHandle, IntoElement, ParentElement, Render, Subscription,
    Window,
};

use super::{DialogShell, PopupDialog};
use crate::terminal::TerminalView;

const TITLE: &str = "Committing changes";
const CLOSE: &str = "Close";

pub(crate) struct CommitProgressDialog {
    shell: DialogShell,
    terminal: Entity<TerminalView>,
    close_focus: FocusHandle,
    _subscription: Subscription,
}

impl CommitProgressDialog {
    pub(crate) fn new(
        popup: Popup,
        output: &Entity<TerminalOutput>,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let terminal =
            cx.new(|cx| TerminalView::new(COMMIT_PROGRESS_TERMINAL_ROWS, TERMINAL_COLUMNS, cx));
        let buffered: Vec<u8> = output.read(cx).chunks().flat_map(str::bytes).collect();
        terminal.update(cx, |terminal, cx| terminal.write(&buffered, cx));
        let subscription = cx.subscribe(output, |this, _, TerminalChunk(chunk), cx| {
            this.terminal
                .update(cx, |terminal, cx| terminal.write(chunk, cx));
        });
        Self {
            shell: DialogShell::new(popup, cx),
            terminal,
            close_focus: cx.focus_handle(),
            _subscription: subscription,
        }
    }
}

impl PopupDialog for CommitProgressDialog {
    fn shell_mut(&mut self) -> &mut DialogShell {
        &mut self.shell
    }

    fn focus_default(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.close_focus.focus(window, cx);
    }
}

impl Render for CommitProgressDialog {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<'_, Self>) -> impl IntoElement {
        let footer = OkCancelButtonGroup::new()
            .ok_text(CLOSE)
            .cancel_button(CancelButton::Hidden)
            .default_focus(&self.close_focus)
            .on_ok(self.shell.cancellation());
        self.shell
            .dialog("commit-progress-dialog", TITLE)
            .maximum_width(HOOK_DIALOG_MAXIMUM_WIDTH)
            .on_submit(self.shell.dismissal())
            .child(self.terminal.clone())
            .footer(footer)
    }
}
