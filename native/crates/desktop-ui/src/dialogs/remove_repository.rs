use desktop_kit::{
    DefaultAction, DialogKind, OkAction, OkCancelButtonGroup, Theme, tokens::dialogs as metrics,
};
use desktop_models::Repository;
use desktop_state::{AppState, Popup};
use gpui_kit::{
    ClickEvent, Context, FocusHandle, IntoElement, ParentElement, Render, Styled, Window, div,
};

use super::{DialogShell, PopupDialog, parts::reference};

pub(crate) struct RemoveRepositoryDialog {
    shell: DialogShell,
    repository: Repository,
    cancel_focus: FocusHandle,
}

impl RemoveRepositoryDialog {
    pub(crate) fn new(popup: Popup, repository: Repository, cx: &mut Context<'_, Self>) -> Self {
        Self {
            shell: DialogShell::new(popup, cx),
            repository,
            cancel_focus: cx.focus_handle(),
        }
    }

    fn remove(&mut self, cx: &mut Context<'_, Self>) {
        let id = self.repository.id;
        self.shell.dismiss(cx);
        AppState::global(cx).update(cx, |state, cx| state.remove_repository(id, cx));
    }
}

impl PopupDialog for RemoveRepositoryDialog {
    fn shell_mut(&mut self) -> &mut DialogShell {
        &mut self.shell
    }

    fn focus_default(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.cancel_focus.focus(window, cx);
    }
}

impl Render for RemoveRepositoryDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let tokens = Theme::tokens(cx);
        let question = format!(
            "Are you sure you want to remove the repository \"{}\" from GitHub Desktop?",
            self.repository.name()
        );
        let path = self
            .repository
            .path
            .as_path()
            .to_string_lossy()
            .into_owned();
        let footer = OkCancelButtonGroup::new()
            .action(OkAction::Destructive)
            .ok_text("Remove")
            .default_focus(&self.cancel_focus)
            .on_ok(cx.listener(|this, _: &ClickEvent, _, cx| this.remove(cx)))
            .on_cancel(self.shell.cancellation());

        self.shell
            .dialog("confirm-remove-repository", "Remove repository")
            .kind(DialogKind::Warning)
            .default_action(DefaultAction::Dismiss)
            .width(metrics::CONFIRM_REMOVE_REPOSITORY_WIDTH)
            .child(div().child(question))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_start()
                    .text_size(tokens.font_size_sm)
                    .text_color(tokens.text_secondary_color)
                    .child("The repository will be removed from GitHub Desktop:")
                    .child(reference(path, tokens).max_w_full()),
            )
            .footer(footer)
    }
}
