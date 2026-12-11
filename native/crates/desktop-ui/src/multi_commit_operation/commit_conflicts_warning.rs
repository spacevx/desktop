use desktop_kit::{DialogKind, OkAction, OkCancelButtonGroup, Theme};
use desktop_models::WorkingDirectoryFileChange;
use desktop_state::{
    AppState, CommitMessage, OperationPopup, Popup, RepositoryState, commit_conflicts,
};
use gpui_kit::{
    App, ClickEvent, Context, Entity, FocusHandle, IntoElement, ParentElement, Render,
    ScrollHandle, SharedString, Window, div,
};

use super::file_list::file_list;
use crate::{
    changes::commit_now,
    dialogs::{DialogShell, PopupDialog, action},
};

const INTRODUCTION: &str = "If you choose to commit, you\u{2019}ll be committing the following conflicted files into your repository:";
const QUESTION: &str = "Are you sure you want to commit these conflicted files?";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CommitCheck {
    Proceed,
    Confirming,
}

pub(crate) fn confirm_conflicted_commit(
    repository: &Entity<RepositoryState>,
    cx: &mut App,
) -> CommitCheck {
    let found = commit_conflicts(repository.read(cx).changes().working_directory().files());
    let app_state = AppState::global(cx);
    if !found.has_excluded_conflicted_files {
        app_state.update(cx, |state, cx| state.clear_banner(None, cx));
    }
    if found.selected_conflicted_files.is_empty() {
        return CommitCheck::Proceed;
    }
    let popup = OperationPopup::CommitConflictsWarning {
        files: found.selected_conflicted_files,
    };
    app_state.update(cx, |state, cx| {
        state.show_popup(Popup::Operation(Box::new(popup)), cx);
    });
    CommitCheck::Confirming
}

pub(crate) struct CommitConflictsWarningDialog {
    shell: DialogShell,
    files: Vec<WorkingDirectoryFileChange>,
    default_focus: FocusHandle,
    scroll: ScrollHandle,
}

impl CommitConflictsWarningDialog {
    pub(crate) fn new(
        popup: Popup,
        files: Vec<WorkingDirectoryFileChange>,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        Self {
            shell: DialogShell::new(popup, cx),
            files,
            default_focus: cx.focus_handle(),
            scroll: ScrollHandle::new(),
        }
    }

    fn commit(&mut self, cx: &mut Context<'_, Self>) {
        self.shell.dismiss(cx);
        let Some(repository) = AppState::global(cx).read(cx).selected_repository().cloned() else {
            return;
        };
        commit_now(&repository, cx);
        AppState::global(cx).update(cx, |state, cx| state.clear_banner(None, cx));
        repository.update(cx, |repository, cx| {
            repository.set_commit_message(CommitMessage::default(), cx);
        });
    }
}

impl PopupDialog for CommitConflictsWarningDialog {
    fn shell_mut(&mut self) -> &mut DialogShell {
        &mut self.shell
    }

    fn focus_default(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.default_focus.focus(window, cx);
    }
}

impl Render for CommitConflictsWarningDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let tokens = Theme::tokens(cx);
        let footer = OkCancelButtonGroup::new()
            .action(OkAction::Destructive)
            .ok_text("Yes, commit files")
            .default_focus(&self.default_focus)
            .on_ok(cx.listener(|this, _: &ClickEvent, _, cx| this.commit(cx)))
            .on_cancel(self.shell.cancellation());
        let files = self
            .files
            .iter()
            .map(|file| SharedString::from(file.path.clone()))
            .collect();
        self.shell
            .dialog(
                "commit-conflict-markers-warning",
                "Confirm committing conflicted files",
            )
            .kind(DialogKind::Warning)
            .on_submit(action(cx, |this, _, cx| this.commit(cx)))
            .child(div().child(INTRODUCTION))
            .child(file_list("conflicted-files", files, &self.scroll, tokens))
            .child(div().child(QUESTION))
            .footer(footer)
    }
}
