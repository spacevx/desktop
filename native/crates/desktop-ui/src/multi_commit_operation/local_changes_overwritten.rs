use desktop_kit::{CancelButton, DialogKind, OkCancelButtonGroup, Theme};
use desktop_state::{AppState, OverwriteConfirmation, Popup, RepositoryState, RetryAction};
use gpui_kit::{
    ClickEvent, Context, Entity, FocusHandle, IntoElement, ParentElement, Render, ScrollHandle,
    SharedString, Task, Window, div,
};

use super::{availability_of, file_list::file_list};
use crate::dialogs::{DialogShell, PopupDialog, action};

const STASH_TEXT: &str = "You can stash your changes now and recover them afterwards.";
const STASH_LABEL: &str = "Stash changes and continue";
const CLOSE_LABEL: &str = "Close";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Progress {
    Idle,
    Stashing,
}

pub(crate) struct LocalChangesOverwrittenDialog {
    shell: DialogShell,
    retry: RetryAction,
    files: Vec<String>,
    progress: Progress,
    default_focus: FocusHandle,
    scroll: ScrollHandle,
    stashing: Option<Task<()>>,
}

fn selected_repository(cx: &gpui_kit::App) -> Option<Entity<RepositoryState>> {
    AppState::global(cx).read(cx).selected_repository().cloned()
}

fn has_existing_stash(cx: &gpui_kit::App) -> bool {
    selected_repository(cx).is_some_and(|repository| repository.read(cx).stash().entry().is_some())
}

impl LocalChangesOverwrittenDialog {
    pub(crate) fn new(
        popup: Popup,
        retry: RetryAction,
        files: Vec<String>,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        Self {
            shell: DialogShell::new(popup, cx),
            retry,
            files,
            progress: Progress::Idle,
            default_focus: cx.focus_handle(),
            scroll: ScrollHandle::new(),
            stashing: None,
        }
    }

    fn can_stash(&self, cx: &gpui_kit::App) -> bool {
        self.progress == Progress::Idle && !has_existing_stash(cx)
    }

    fn submit(&mut self, cx: &mut Context<'_, Self>) {
        let repository = selected_repository(cx);
        let Some(repository) = repository.filter(|_| self.can_stash(cx)) else {
            self.shell.dismiss(cx);
            return;
        };
        self.progress = Progress::Stashing;
        cx.notify();
        let stashed = repository.update(cx, |repository, cx| {
            repository.stash_all_changes(OverwriteConfirmation::Confirmed, cx)
        });
        let retry = self.retry.clone();
        self.stashing = Some(cx.spawn(async move |this, cx| {
            stashed.await;
            this.update(cx, |this, cx| {
                this.shell.dismiss(cx);
                repository.update(cx, |repository, cx| repository.retry(retry, cx));
            })
            .ok();
        }));
    }

    fn message(&self) -> String {
        let suffix = if self.files.is_empty() {
            ""
        } else {
            " The following files would be overwritten:"
        };
        format!(
            "Unable to {} when changes are present on your branch.{suffix}",
            self.retry.name()
        )
    }
}

impl PopupDialog for LocalChangesOverwrittenDialog {
    fn shell_mut(&mut self) -> &mut DialogShell {
        &mut self.shell
    }

    fn focus_default(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.default_focus.focus(window, cx);
    }
}

impl Render for LocalChangesOverwrittenDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let tokens = Theme::tokens(cx);
        let can_stash = self.can_stash(cx);
        let availability = availability_of(self.progress == Progress::Idle);
        let footer = if can_stash {
            OkCancelButtonGroup::new()
                .ok_text(STASH_LABEL)
                .cancel_text(CLOSE_LABEL)
                .ok_availability(availability)
                .cancel_availability(availability)
                .default_focus(&self.default_focus)
                .on_ok(cx.listener(|this, _: &ClickEvent, _, cx| this.submit(cx)))
                .on_cancel(self.shell.cancellation())
        } else {
            OkCancelButtonGroup::new()
                .ok_text(CLOSE_LABEL)
                .cancel_button(CancelButton::Hidden)
                .ok_availability(availability)
                .default_focus(&self.default_focus)
                .on_ok(self.shell.cancellation())
        };
        let files: Vec<SharedString> = self.files.iter().cloned().map(SharedString::from).collect();
        let list = (!files.is_empty())
            .then(|| file_list("local-changes-files", files, &self.scroll, tokens));
        self.shell
            .dialog("local-changes-overwritten", "Error")
            .kind(DialogKind::Error)
            .on_submit(action(cx, |this, _, cx| this.submit(cx)))
            .child(div().child(self.message()))
            .children(list)
            .children(can_stash.then(|| div().child(STASH_TEXT)))
            .footer(footer)
    }
}
