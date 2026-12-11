use desktop_state::{IntegrationPopup, Popup};
use gpui_kit::{AnyElement, App, AppContext, Context, Entity, IntoElement, Window};

use super::{
    install_git::InstallGitDialog,
    integration_errors::{EditorErrorDialog, ShellErrorDialog},
    open_with_external_editor::OpenWithExternalEditorDialog,
};
use crate::popups::{PopupLayer, focus_default, mark_closed};

pub(crate) enum IntegrationPopupView {
    EditorError(Entity<EditorErrorDialog>),
    ShellError(Entity<ShellErrorDialog>),
    InstallGit(Entity<InstallGitDialog>),
    OpenWith(Entity<OpenWithExternalEditorDialog>),
}

impl IntegrationPopupView {
    pub(crate) fn new(
        popup: &IntegrationPopup,
        window: &mut Window,
        cx: &mut Context<'_, PopupLayer>,
    ) -> Self {
        let shown = Popup::Integration(Box::new(popup.clone()));
        match popup.clone() {
            IntegrationPopup::ExternalEditorFailed {
                message,
                suggestion,
            } => Self::EditorError(
                cx.new(|cx| EditorErrorDialog::new(shown, message, suggestion, cx)),
            ),
            IntegrationPopup::OpenShellFailed { message } => {
                Self::ShellError(cx.new(|cx| ShellErrorDialog::new(shown, message, cx)))
            }
            IntegrationPopup::InstallGit { path } => {
                Self::InstallGit(cx.new(|cx| InstallGitDialog::new(shown, path, cx)))
            }
            IntegrationPopup::OpenWithExternalEditor { path } => Self::OpenWith(
                cx.new(|cx| OpenWithExternalEditorDialog::new(shown, path, window, cx)),
            ),
        }
    }

    pub(crate) fn element(&self) -> AnyElement {
        match self {
            Self::EditorError(view) => view.clone().into_any_element(),
            Self::ShellError(view) => view.clone().into_any_element(),
            Self::InstallGit(view) => view.clone().into_any_element(),
            Self::OpenWith(view) => view.clone().into_any_element(),
        }
    }

    pub(crate) fn focus_default(&self, window: &mut Window, cx: &mut App) {
        match self {
            Self::EditorError(view) => focus_default(view, window, cx),
            Self::ShellError(view) => focus_default(view, window, cx),
            Self::InstallGit(view) => focus_default(view, window, cx),
            Self::OpenWith(view) => focus_default(view, window, cx),
        }
    }

    pub(crate) fn mark_closed(&self, cx: &mut App) {
        match self {
            Self::EditorError(view) => mark_closed(view, cx),
            Self::ShellError(view) => mark_closed(view, cx),
            Self::InstallGit(view) => mark_closed(view, cx),
            Self::OpenWith(view) => mark_closed(view, cx),
        }
    }
}
