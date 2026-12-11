use desktop_kit::{Availability, DialogKind, OkCancelButtonGroup, Theme, tokens::Tokens};
use desktop_state::Popup;
use gpui_kit::{
    AnyElement, Context, Div, FocusHandle, IntoElement, ParentElement, Render, Styled, Window, div,
};

use crate::dialogs::{
    DialogShell, PopupDialog,
    parts::{paragraph, reference, words},
};

const CONTINUE_IN_BROWSER: &str = "Continue in browser";
const SAML_QUESTION: &str =
    "Would you like to open a browser to grant GitHub Desktop permission to access the repository?";
const WORKFLOW_QUESTION: &str =
    "Would you like to open a browser to grant GitHub Desktop permission to update workflow files?";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Reauthorization {
    Organization(String),
    Workflow(String),
}

impl Reauthorization {
    const fn dialog_id(&self) -> &'static str {
        match self {
            Self::Organization(_) => "saml-reauth-required",
            Self::Workflow(_) => "workflow-push-rejected",
        }
    }

    const fn title(&self) -> &'static str {
        match self {
            Self::Organization(_) => "Re-authorization required",
            Self::Workflow(_) => "Push rejected",
        }
    }

    fn explanation(&self, tokens: &Tokens) -> Div {
        match self {
            Self::Organization(organization) => div().child(format!(
                "The \"{organization}\" organization has enabled or enforced SAML SSO. To access this repository, you must sign in again and grant GitHub Desktop permission to access the organization's repositories."
            )),
            Self::Workflow(path) => paragraph(tokens)
                .children(words(
                    "The push was rejected by the server for containing a modification to the workflow file",
                ))
                .child(div().flex().flex_row().child(reference(path.clone(), tokens)).child("."))
                .children(words(
                    "In order to be able to push to workflow files GitHub Desktop needs to request additional permissions.",
                )),
        }
    }

    const fn question(&self) -> &'static str {
        match self {
            Self::Organization(_) => SAML_QUESTION,
            Self::Workflow(_) => WORKFLOW_QUESTION,
        }
    }
}

pub(crate) struct ReauthorizationDialog {
    shell: DialogShell,
    reauthorization: Reauthorization,
    close_focus: FocusHandle,
}

impl ReauthorizationDialog {
    pub(crate) fn new(
        popup: Popup,
        reauthorization: Reauthorization,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        Self {
            shell: DialogShell::new(popup, cx),
            reauthorization,
            close_focus: cx.focus_handle(),
        }
    }

    fn content(&self, tokens: &Tokens) -> [AnyElement; 2] {
        [
            self.reauthorization.explanation(tokens).into_any_element(),
            div()
                .child(self.reauthorization.question())
                .into_any_element(),
        ]
    }
}

impl PopupDialog for ReauthorizationDialog {
    fn shell_mut(&mut self) -> &mut DialogShell {
        &mut self.shell
    }

    fn focus_default(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.close_focus.focus(window, cx);
    }
}

impl Render for ReauthorizationDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let tokens = Theme::tokens(cx);
        let footer = OkCancelButtonGroup::new()
            .ok_text(CONTINUE_IN_BROWSER)
            .ok_availability(Availability::Disabled)
            .on_cancel(self.shell.cancellation());
        self.shell
            .dialog(
                self.reauthorization.dialog_id(),
                self.reauthorization.title(),
            )
            .kind(DialogKind::Error)
            .close_button_focus(&self.close_focus)
            .children(self.content(tokens))
            .footer(footer)
    }
}
