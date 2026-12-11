use desktop_kit::{
    Checkbox, CheckboxValue, DefaultAction, DialogKind, LinkButton, OkAction, OkCancelButtonGroup,
    Theme, tokens::layout,
};
use desktop_state::{AppState, FilteredCommitConfirmation, Popup, RepositoryState};
use gpui_kit::{
    App, ClickEvent, Context, Entity, FocusHandle, IntoElement, ParentElement, Render, Styled,
    Window, div,
};

use super::{
    DialogShell, PopupDialog,
    parts::{paragraph, words},
};
use crate::changes::commit_included_files;

const TITLE: &str = "Commit filtered changes?";
const DO_NOT_SHOW_AGAIN: &str = "Do not show this message again";

pub(crate) struct ConfirmCommitFilteredChangesDialog {
    shell: DialogShell,
    confirmation: FilteredCommitConfirmation,
    cancel_focus: FocusHandle,
}

fn selected_repository(cx: &App) -> Option<Entity<RepositoryState>> {
    AppState::global(cx).read(cx).selected_repository().cloned()
}

impl ConfirmCommitFilteredChangesDialog {
    pub(crate) fn new(popup: Popup, cx: &mut Context<'_, Self>) -> Self {
        Self {
            shell: DialogShell::new(popup, cx),
            confirmation: FilteredCommitConfirmation::Ask,
            cancel_focus: cx.focus_handle(),
        }
    }

    fn toggle_do_not_show_again(&mut self, cx: &mut Context<'_, Self>) {
        self.confirmation = match self.confirmation {
            FilteredCommitConfirmation::Ask => FilteredCommitConfirmation::Skip,
            FilteredCommitConfirmation::Skip => FilteredCommitConfirmation::Ask,
        };
        cx.notify();
    }

    fn show_files_to_be_committed(&mut self, cx: &mut Context<'_, Self>) {
        if let Some(repository) = selected_repository(cx) {
            repository.update(cx, |repository, cx| {
                repository.show_files_to_be_committed(cx);
            });
        }
        self.shell.dismiss(cx);
    }

    fn commit_anyway(&mut self, cx: &mut Context<'_, Self>) {
        let confirmation = self.confirmation;
        AppState::global(cx).update(cx, |state, cx| {
            state.set_filtered_commit_confirmation(confirmation, cx);
        });
        if let Some(repository) = selected_repository(cx) {
            commit_included_files(&repository, cx);
        }
        self.shell.dismiss(cx);
    }
}

impl PopupDialog for ConfirmCommitFilteredChangesDialog {
    fn shell_mut(&mut self) -> &mut DialogShell {
        &mut self.shell
    }

    fn focus_default(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.cancel_focus.focus(window, cx);
    }
}

impl Render for ConfirmCommitFilteredChangesDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let tokens = Theme::tokens(cx);
        let hidden_changes = LinkButton::new("hidden-changes-link", "hidden changes").on_click(
            cx.listener(|this, _: &ClickEvent, _, cx| this.show_files_to_be_committed(cx)),
        );
        let value = match self.confirmation {
            FilteredCommitConfirmation::Ask => CheckboxValue::Off,
            FilteredCommitConfirmation::Skip => CheckboxValue::On,
        };
        let entity = cx.weak_entity();
        let checkbox = Checkbox::new("do-not-show-again", DO_NOT_SHOW_AGAIN)
            .value(value)
            .on_change(move |_value, _window, cx| {
                entity
                    .update(
                        cx,
                        ConfirmCommitFilteredChangesDialog::toggle_do_not_show_again,
                    )
                    .ok();
            });
        let footer = OkCancelButtonGroup::new()
            .action(OkAction::Destructive)
            .ok_text("Commit anyway")
            .default_focus(&self.cancel_focus)
            .on_ok(cx.listener(|this, _: &ClickEvent, _, cx| this.commit_anyway(cx)))
            .on_cancel(self.shell.cancellation());

        self.shell
            .dialog("hidden-changes", TITLE)
            .kind(DialogKind::Warning)
            .default_action(DefaultAction::Dismiss)
            .width(layout::DIALOG_MAXIMUM_WIDTH)
            .child(
                paragraph(tokens)
                    .children(words("You have a filter applied. There are"))
                    .child(hidden_changes)
                    .children(words(
                        "that will be committed. Are you sure you want to commit these changes?",
                    )),
            )
            .child(div().flex().child(checkbox))
            .footer(footer)
    }
}
