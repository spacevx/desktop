use desktop_kit::{DialogKind, OkAction, OkCancelButtonGroup, tokens::merge as metrics};
use desktop_state::{MultiCommitOperationKind, MultiCommitOperationState, Popup, RepositoryState};
use gpui_kit::{
    App, ClickEvent, Context, Entity, FocusHandle, IntoElement, ParentElement, Render, Window, div,
};

use super::availability_of;
use crate::dialogs::{DialogShell, PopupDialog, action};

const DISCARDED_RESOLUTIONS: &str = "This will take you back to the original branch state and the conflicts you have already resolved will be discarded.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Progress {
    Idle,
    Aborting,
}

pub(crate) struct ConfirmAbortDialog {
    shell: DialogShell,
    repository: Entity<RepositoryState>,
    kind: MultiCommitOperationKind,
    progress: Progress,
    default_focus: FocusHandle,
}

fn kind_of(repository: &Entity<RepositoryState>, cx: &App) -> MultiCommitOperationKind {
    repository.read(cx).multi_commit_operation().map_or(
        MultiCommitOperationKind::Merge,
        MultiCommitOperationState::kind,
    )
}

impl ConfirmAbortDialog {
    pub(crate) fn new(
        popup: Popup,
        repository: Entity<RepositoryState>,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        Self {
            shell: DialogShell::new(popup, cx),
            kind: kind_of(&repository, cx),
            repository,
            progress: Progress::Idle,
            default_focus: cx.focus_handle(),
        }
    }

    fn abort(&mut self, cx: &mut Context<'_, Self>) {
        if self.progress == Progress::Aborting {
            return;
        }
        self.progress = Progress::Aborting;
        cx.notify();
        self.repository.update(cx, RepositoryState::abort_operation);
    }

    fn return_to_conflicts(&mut self, cx: &mut Context<'_, Self>) {
        self.repository
            .update(cx, RepositoryState::return_to_conflicts);
    }
}

impl PopupDialog for ConfirmAbortDialog {
    fn shell_mut(&mut self) -> &mut DialogShell {
        &mut self.shell
    }

    fn focus_default(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.default_focus.focus(window, cx);
    }
}

impl Render for ConfirmAbortDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let availability = availability_of(self.progress == Progress::Idle);
        let footer = OkCancelButtonGroup::new()
            .action(OkAction::Destructive)
            .ok_text(self.kind.abort_label())
            .ok_availability(availability)
            .cancel_availability(availability)
            .default_focus(&self.default_focus)
            .on_ok(cx.listener(|this, _: &ClickEvent, _, cx| this.abort(cx)))
            .on_cancel(cx.listener(|this, _: &ClickEvent, _, cx| this.return_to_conflicts(cx)));
        self.shell
            .dialog("abort-warning", self.kind.confirm_abort_title())
            .kind(DialogKind::Warning)
            .width(metrics::ABORT_DIALOG_WIDTH)
            .on_submit(action(cx, |this, _, cx| this.abort(cx)))
            .on_dismissed(action(cx, |this, _, cx| this.return_to_conflicts(cx)))
            .child(div().child(self.kind.confirm_abort_question()))
            .child(div().child(DISCARDED_RESOLUTIONS))
            .footer(footer)
    }
}
