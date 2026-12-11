use desktop_kit::{
    Checkbox, CheckboxValue, DialogDismissal, DialogKind, OkAction, OkCancelButtonGroup, Theme,
    tokens::{Tokens, stash as metrics, typography},
};
use desktop_models::WorkingDirectoryFileChange;
use desktop_state::{
    AppState, Confirmation, ConfirmationSetting, DiscardMode, DiscardRequest, DiscardScope, Popup,
};
use gpui_kit::{
    AnyElement, App, ClickEvent, Context, FocusHandle, InteractiveElement, IntoElement,
    ParentElement, Render, SharedString, StatefulInteractiveElement, Styled, Task, Window, div,
};

use super::{DialogShell, PopupDialog, parts::enabled_when};

const DO_NOT_SHOW_AGAIN: &str = "Do not show this message again";

pub(super) fn skip_checkbox<T: 'static>(
    id: &'static str,
    value: CheckboxValue,
    cx: &Context<'_, T>,
    handler: fn(&mut T, CheckboxValue),
) -> Checkbox {
    let dialog = cx.weak_entity();
    Checkbox::new(id, DO_NOT_SHOW_AGAIN)
        .value(value)
        .on_change(move |value, _window, cx| {
            dialog
                .update(cx, |this, cx| {
                    handler(this, value);
                    cx.notify();
                })
                .ok();
        })
}

pub(super) fn remember_confirmation(
    confirmation: Confirmation,
    value: CheckboxValue,
    cx: &mut App,
) {
    let is_asking = value != CheckboxValue::On;
    AppState::global(cx).update(cx, |state, cx| {
        state.set_confirmation(confirmation, is_asking, cx);
    });
}

pub(super) fn monospace_path(path: &str) -> AnyElement {
    div()
        .font_family(typography::MONOSPACE_FAMILY)
        .child(SharedString::from(path.to_owned()))
        .into_any_element()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Progress {
    Idle,
    Running,
}

pub(crate) struct ConfirmDiscardChangesDialog {
    shell: DialogShell,
    request: DiscardRequest,
    skip: CheckboxValue,
    progress: Progress,
    cancel_focus: FocusHandle,
    discarding: Option<Task<()>>,
}

impl ConfirmDiscardChangesDialog {
    pub(crate) fn new(popup: Popup, request: DiscardRequest, cx: &mut Context<'_, Self>) -> Self {
        Self {
            shell: DialogShell::new(popup, cx),
            request,
            skip: CheckboxValue::Off,
            progress: Progress::Idle,
            cancel_focus: cx.focus_handle(),
            discarding: None,
        }
    }

    fn discard(&mut self, cx: &mut Context<'_, Self>) {
        let app_state = AppState::global(cx);
        let Some(repository) = app_state.read(cx).selected_repository().cloned() else {
            self.shell.dismiss(cx);
            return;
        };
        let mode = app_state.read(cx).discard_mode();
        let files = self.request.files.clone();
        let task = repository.update(cx, |repository, cx| {
            repository.discard_changes(files, mode, cx)
        });
        if self.request.setting == ConfirmationSetting::Shown {
            remember_confirmation(Confirmation::DiscardChanges, self.skip, cx);
        }
        self.progress = Progress::Running;
        cx.notify();
        self.discarding = Some(cx.spawn(async move |this, cx| {
            task.await;
            this.update(cx, |this, cx| this.shell.dismiss(cx)).ok();
        }));
    }

    fn file_list(&self, tokens: &Tokens) -> AnyElement {
        let Some(files) = self.request.listed_files() else {
            let count = self.request.files.len();
            return div()
                .child(format!(
                    "Are you sure you want to discard all {count} changed files?"
                ))
                .into_any_element();
        };
        div()
            .flex()
            .flex_col()
            .child("Are you sure you want to discard all changes to:")
            .child(
                div()
                    .id("discard-changes-file-list")
                    .flex()
                    .flex_col()
                    .my(tokens.spacing)
                    .max_h(metrics::DISCARD_FILE_LIST_MAXIMUM_HEIGHT)
                    .overflow_y_scroll()
                    .children(files.iter().map(|file| monospace_path(&file.path))),
            )
            .into_any_element()
    }
}

impl PopupDialog for ConfirmDiscardChangesDialog {
    fn shell_mut(&mut self) -> &mut DialogShell {
        &mut self.shell
    }

    fn focus_default(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.cancel_focus.focus(window, cx);
    }
}

const fn discard_titles(scope: DiscardScope) -> (&'static str, &'static str) {
    match scope {
        DiscardScope::Selected => ("Confirm discard changes", "Discard changes"),
        DiscardScope::All => ("Confirm discard all changes", "Discard all changes"),
    }
}

pub(super) const fn dismissal_while(progress: Progress) -> DialogDismissal {
    match progress {
        Progress::Idle => DialogDismissal::Allowed,
        Progress::Running => DialogDismissal::Disabled,
    }
}

impl Render for ConfirmDiscardChangesDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let tokens = Theme::tokens(cx);
        let (title, ok_text) = discard_titles(self.request.scope);
        let availability = enabled_when(self.progress == Progress::Idle);
        let footer = OkCancelButtonGroup::new()
            .action(OkAction::Destructive)
            .ok_text(ok_text)
            .ok_availability(availability)
            .cancel_availability(availability)
            .default_focus(&self.cancel_focus)
            .on_ok(cx.listener(|this, _: &ClickEvent, _, cx| this.discard(cx)))
            .on_cancel(self.shell.cancellation());
        let checkbox = (self.request.setting == ConfirmationSetting::Shown).then(|| {
            skip_checkbox(
                "confirm-discard-changes",
                self.skip,
                cx,
                |this: &mut Self, value| {
                    this.skip = value;
                },
            )
        });
        self.shell
            .dialog("discard-changes", title)
            .kind(DialogKind::Warning)
            .dismissal(dismissal_while(self.progress))
            .on_submit(super::action(cx, |this, _, cx| this.discard(cx)))
            .child(self.file_list(tokens))
            .child("Changes can be restored by retrieving them from the Recycle Bin.")
            .children(checkbox)
            .footer(footer)
    }
}

pub(crate) struct DiscardChangesRetryDialog {
    shell: DialogShell,
    files: Vec<WorkingDirectoryFileChange>,
    skip: CheckboxValue,
    progress: Progress,
    cancel_focus: FocusHandle,
    discarding: Option<Task<()>>,
}

impl DiscardChangesRetryDialog {
    pub(crate) fn new(
        popup: Popup,
        files: Vec<WorkingDirectoryFileChange>,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        Self {
            shell: DialogShell::new(popup, cx),
            files,
            skip: CheckboxValue::Off,
            progress: Progress::Idle,
            cancel_focus: cx.focus_handle(),
            discarding: None,
        }
    }

    fn discard(&mut self, cx: &mut Context<'_, Self>) {
        let Some(repository) = AppState::global(cx).read(cx).selected_repository().cloned() else {
            self.shell.dismiss(cx);
            return;
        };
        let files = self.files.clone();
        let mode = DiscardMode::DeletePermanently;
        let task = repository.update(cx, |repository, cx| {
            repository.discard_changes(files, mode, cx)
        });
        remember_confirmation(Confirmation::DiscardChangesPermanently, self.skip, cx);
        self.progress = Progress::Running;
        cx.notify();
        self.discarding = Some(cx.spawn(async move |this, cx| {
            task.await;
            this.update(cx, |this, cx| this.shell.dismiss(cx)).ok();
        }));
    }
}

impl PopupDialog for DiscardChangesRetryDialog {
    fn shell_mut(&mut self) -> &mut DialogShell {
        &mut self.shell
    }

    fn focus_default(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.cancel_focus.focus(window, cx);
    }
}

fn reason(text: &'static str, tokens: &Tokens) -> AnyElement {
    div()
        .flex()
        .flex_row()
        .gap(tokens.spacing_half)
        .child("\u{2022}")
        .child(text)
        .into_any_element()
}

impl Render for DiscardChangesRetryDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let tokens = Theme::tokens(cx);
        let availability = enabled_when(self.progress == Progress::Idle);
        let footer = OkCancelButtonGroup::new()
            .action(OkAction::Destructive)
            .ok_text("Permanently discard changes")
            .ok_availability(availability)
            .cancel_availability(availability)
            .default_focus(&self.cancel_focus)
            .on_ok(cx.listener(|this, _: &ClickEvent, _, cx| this.discard(cx)))
            .on_cancel(self.shell.cancellation());
        let reasons = div()
            .flex()
            .flex_col()
            .mb(tokens.spacing)
            .child("Common reasons are:")
            .child(reason(
                "The Recycle Bin is configured to delete items immediately.",
                tokens,
            ))
            .child(reason("Restricted access to move the file(s).", tokens));
        let checkbox = skip_checkbox(
            "confirm-discard-changes-permanently",
            self.skip,
            cx,
            |this: &mut Self, value| this.skip = value,
        );
        self.shell
            .dialog(
                "discard-changes-retry",
                "Discarded changes will be unrecoverable",
            )
            .kind(DialogKind::Error)
            .dismissal(dismissal_while(self.progress))
            .on_submit(super::action(cx, |this, _, cx| this.discard(cx)))
            .child("Failed to discard changes to Recycle Bin.")
            .child(reasons)
            .child("These changes will be unrecoverable from the Recycle Bin.")
            .child(checkbox)
            .footer(footer)
    }
}
