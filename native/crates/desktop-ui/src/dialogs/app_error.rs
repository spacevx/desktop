use desktop_kit::{
    CancelButton, DialogDismissal, DialogKind, OkCancelButtonGroup, Theme,
    scroll::{ScrollbarVisibility, scrollbar},
    tokens::dialogs as metrics,
};
use desktop_state::Popup;
use gpui_kit::{
    Context, FocusHandle, InteractiveElement, IntoElement, ParentElement, Render, ScrollHandle,
    SharedString, StatefulInteractiveElement, Styled, Window, div,
};

use super::{DialogShell, PopupDialog};

pub(crate) struct AppErrorDialog {
    shell: DialogShell,
    message: SharedString,
    close_focus: FocusHandle,
    scroll: ScrollHandle,
}

impl AppErrorDialog {
    pub(crate) fn new(popup: Popup, message: SharedString, cx: &mut Context<'_, Self>) -> Self {
        Self {
            shell: DialogShell::new(popup, cx),
            message,
            close_focus: cx.focus_handle(),
            scroll: ScrollHandle::new(),
        }
    }
}

impl PopupDialog for AppErrorDialog {
    fn shell_mut(&mut self) -> &mut DialogShell {
        &mut self.shell
    }

    fn focus_default(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.close_focus.focus(window, cx);
    }
}

impl Render for AppErrorDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let tokens = Theme::tokens(cx);
        let maximum_height = metrics::APP_ERROR_CONTENT_MAXIMUM_HEIGHT
            - tokens.spacing_double
            - tokens.spacing_double;
        let footer = OkCancelButtonGroup::new()
            .ok_text("Close")
            .cancel_button(CancelButton::Hidden)
            .default_focus(&self.close_focus)
            .on_ok(self.shell.cancellation());

        self.shell
            .dialog("app-error", "Error")
            .kind(DialogKind::Error)
            .dismissal(DialogDismissal::NotFromBackdrop)
            .on_submit(self.shell.dismissal())
            .child(
                div()
                    .relative()
                    .min_w_0()
                    .child(
                        div()
                            .id("app-error-message")
                            .max_h(maximum_height)
                            .overflow_y_scroll()
                            .track_scroll(&self.scroll)
                            .child(self.message.clone()),
                    )
                    .child(scrollbar(&self.scroll, ScrollbarVisibility::Always, tokens)),
            )
            .footer(footer)
    }
}
