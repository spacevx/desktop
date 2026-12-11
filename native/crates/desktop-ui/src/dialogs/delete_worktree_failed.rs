use std::{path::PathBuf, rc::Rc};

use desktop_kit::{
    DialogKind, OkAction, OkCancelButtonGroup, Theme,
    tokens::{Tokens, typography, worktrees as metrics},
};
use desktop_models::WorktreeEntry;
use desktop_state::{AppState, DeleteWorktreeOptions, Popup, WorktreeFailure};
use gpui_kit::{
    AnyElement, App, ClickEvent, Context, FocusHandle, InteractiveElement, IntoElement,
    ParentElement, Render, ScrollHandle, SharedString, StatefulInteractiveElement, Styled, Task,
    Window, div,
};

use super::{
    DialogShell, PopupDialog,
    delete_worktree::{named, worktree_name},
    discard_changes::{Progress, dismissal_while},
    parts::enabled_when,
};

pub(crate) struct DeleteWorktreeFailedDialog {
    shell: DialogShell,
    path: PathBuf,
    options: DeleteWorktreeOptions,
    failure: WorktreeFailure,
    original: Option<Rc<WorktreeEntry>>,
    progress: Progress,
    ok_focus: FocusHandle,
    scroll: ScrollHandle,
    deleting: Option<Task<()>>,
}

pub(crate) struct DeleteFailure {
    pub(crate) path: PathBuf,
    pub(crate) options: DeleteWorktreeOptions,
    pub(crate) failure: WorktreeFailure,
    pub(crate) original: Option<WorktreeEntry>,
}

fn terminal(output: &str, scroll: &ScrollHandle, tokens: &Tokens) -> AnyElement {
    let rows = metrics::TERMINAL_LINE_HEIGHT * metrics::TERMINAL_ROWS;
    let columns = metrics::TERMINAL_COLUMN_WIDTH * metrics::TERMINAL_COLUMNS;
    div()
        .id("delete-worktree-failed-output")
        .flex_none()
        .w(columns + tokens.spacing + tokens.spacing)
        .max_w_full()
        .h(rows + tokens.spacing + tokens.spacing)
        .p(tokens.spacing)
        .mb(tokens.spacing)
        .overflow_y_scroll()
        .track_scroll(scroll)
        .bg(metrics::TERMINAL_BACKGROUND_COLOR)
        .text_color(metrics::TERMINAL_TEXT_COLOR)
        .font_family(typography::MONOSPACE_FAMILY)
        .text_size(metrics::TERMINAL_FONT_SIZE)
        .line_height(metrics::TERMINAL_LINE_HEIGHT)
        .child(SharedString::from(output.to_owned()))
        .into_any_element()
}

fn switch_back(original: Option<&WorktreeEntry>, cx: &mut App) {
    if let Some(original) = original.cloned() {
        AppState::global(cx).update(cx, |state, cx| state.switch_worktree(original, cx).detach());
    }
}

impl DeleteWorktreeFailedDialog {
    pub(crate) fn new(popup: Popup, failure: DeleteFailure, cx: &mut Context<'_, Self>) -> Self {
        Self {
            shell: DialogShell::new(popup, cx),
            path: failure.path,
            options: failure.options,
            failure: failure.failure,
            original: failure.original.map(Rc::new),
            progress: Progress::Idle,
            ok_focus: cx.focus_handle(),
            scroll: ScrollHandle::new(),
            deleting: None,
        }
    }

    fn force_delete(&mut self, cx: &mut Context<'_, Self>) {
        if self.progress == Progress::Running {
            return;
        }
        let path = self.path.clone();
        let options = self.options.forced();
        let task =
            AppState::global(cx).update(cx, |state, cx| state.delete_worktree(path, options, cx));
        self.progress = Progress::Running;
        cx.notify();
        self.deleting = Some(cx.spawn(async move |this, cx| {
            task.await;
            this.update(cx, |this, cx| this.shell.dismiss(cx)).ok();
        }));
    }

    fn dismissal(&self) -> impl Fn(&mut Window, &mut App) + Clone + 'static {
        let original = self.original.clone();
        let dismiss = self.shell.dismissal();
        move |window, cx| {
            switch_back(original.as_deref(), cx);
            dismiss(window, cx);
        }
    }

    fn error_message(&self, tokens: &Tokens) -> AnyElement {
        match &self.failure {
            WorktreeFailure::Terminal(output) => terminal(output, &self.scroll, tokens),
            WorktreeFailure::Message(message) => div()
                .child(SharedString::from(message.clone()))
                .into_any_element(),
        }
    }
}

impl PopupDialog for DeleteWorktreeFailedDialog {
    fn shell_mut(&mut self) -> &mut DialogShell {
        &mut self.shell
    }

    fn focus_default(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.ok_focus.focus(window, cx);
    }
}

impl Render for DeleteWorktreeFailedDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let tokens = Theme::tokens(cx);
        let name = worktree_name(&self.path);
        let availability = enabled_when(self.progress == Progress::Idle);
        let dismissal = self.dismissal();
        let footer = OkCancelButtonGroup::new()
            .action(OkAction::Destructive)
            .ok_text("Forcefully delete")
            .ok_availability(availability)
            .cancel_availability(availability)
            .default_focus(&self.ok_focus)
            .on_ok(cx.listener(|this, _: &ClickEvent, _, cx| this.force_delete(cx)))
            .on_cancel({
                let dismissal = dismissal.clone();
                move |_, window, cx| dismissal(window, cx)
            });
        self.shell
            .dialog("delete-worktree-failed", "Delete worktree failed")
            .kind(DialogKind::Error)
            .maximum_width(metrics::DELETE_WORKTREE_FAILED_MAXIMUM_WIDTH)
            .dismissal(dismissal_while(self.progress))
            .on_dismissed(dismissal)
            .on_submit(super::action(cx, |this, _, cx| this.force_delete(cx)))
            .child(named("Deleting the worktree", &name, "failed.", tokens))
            .child(self.error_message(tokens))
            .child(named(
                "Would you like to forcefully delete the worktree",
                &name,
                "?",
                tokens,
            ))
            .footer(footer)
    }
}
