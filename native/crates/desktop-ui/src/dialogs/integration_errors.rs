use desktop_kit::{CancelButton, DialogKind, OkCancelButtonGroup, tokens::integrations as metrics};
use desktop_state::{
    AppState, EditorErrorSuggestion, Popup, PreferencesTab, SUGGESTED_EDITOR_NAME,
    SUGGESTED_EDITOR_URL,
};
use gpui_kit::{
    App, ClickEvent, Context, FocusHandle, IntoElement, ParentElement, Render, SharedString,
    Window, div,
};

use super::{DialogShell, PopupDialog};

const OPEN_OPTIONS_LABEL: &str = "Open options";

fn open_options(shell: &DialogShell, cx: &mut App) {
    shell.dismiss(cx);
    AppState::global(cx).update(cx, |state, cx| {
        state.show_preferences(PreferencesTab::Integrations, cx);
    });
}

pub(crate) struct EditorErrorDialog {
    shell: DialogShell,
    message: SharedString,
    suggestion: EditorErrorSuggestion,
    ok_focus: FocusHandle,
}

impl EditorErrorDialog {
    pub(crate) fn new(
        popup: Popup,
        message: String,
        suggestion: EditorErrorSuggestion,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        Self {
            shell: DialogShell::new(popup, cx),
            message: message.into(),
            suggestion,
            ok_focus: cx.focus_handle(),
        }
    }

    fn footer(&self, cx: &Context<'_, Self>) -> OkCancelButtonGroup {
        let group = OkCancelButtonGroup::new()
            .default_focus(&self.ok_focus)
            .on_ok(self.shell.cancellation());
        match self.suggestion {
            EditorErrorSuggestion::Nothing => group.cancel_button(CancelButton::Hidden),
            EditorErrorSuggestion::Preferences => group
                .ok_text("Close")
                .cancel_text(OPEN_OPTIONS_LABEL)
                .on_cancel(cx.listener(|this, _: &ClickEvent, _, cx| {
                    open_options(&this.shell, cx);
                })),
            EditorErrorSuggestion::DefaultEditor => group
                .ok_text("Close")
                .cancel_text(format!("Download {SUGGESTED_EDITOR_NAME}"))
                .on_cancel(cx.listener(|_, _: &ClickEvent, _, cx| {
                    cx.open_url(SUGGESTED_EDITOR_URL);
                })),
        }
    }
}

impl PopupDialog for EditorErrorDialog {
    fn shell_mut(&mut self) -> &mut DialogShell {
        &mut self.shell
    }

    fn focus_default(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.ok_focus.focus(window, cx);
    }
}

impl Render for EditorErrorDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let footer = self.footer(cx);
        self.shell
            .dialog("external-editor-error", "Unable to open external editor")
            .kind(DialogKind::Error)
            .width(metrics::EXTERNAL_EDITOR_ERROR_WIDTH)
            .on_submit(self.shell.dismissal())
            .child(div().child(self.message.clone()))
            .footer(footer)
    }
}

pub(crate) struct ShellErrorDialog {
    shell: DialogShell,
    message: SharedString,
    ok_focus: FocusHandle,
}

impl ShellErrorDialog {
    pub(crate) fn new(popup: Popup, message: String, cx: &mut Context<'_, Self>) -> Self {
        Self {
            shell: DialogShell::new(popup, cx),
            message: message.into(),
            ok_focus: cx.focus_handle(),
        }
    }
}

impl PopupDialog for ShellErrorDialog {
    fn shell_mut(&mut self) -> &mut DialogShell {
        &mut self.shell
    }

    fn focus_default(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.ok_focus.focus(window, cx);
    }
}

impl Render for ShellErrorDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let footer = OkCancelButtonGroup::new()
            .ok_text("Close")
            .cancel_text(OPEN_OPTIONS_LABEL)
            .on_cancel(cx.listener(|this, _: &ClickEvent, _, cx| {
                open_options(&this.shell, cx);
            }))
            .default_focus(&self.ok_focus)
            .on_ok(self.shell.cancellation());
        self.shell
            .dialog("shell-error", "Unable to open shell")
            .kind(DialogKind::Error)
            .on_submit(self.shell.dismissal())
            .child(div().child(self.message.clone()))
            .footer(footer)
    }
}
