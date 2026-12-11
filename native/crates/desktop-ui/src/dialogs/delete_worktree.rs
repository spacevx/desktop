use std::path::{Path, PathBuf};

use desktop_kit::{
    CheckboxValue, DialogKind, OkAction, OkCancelButtonGroup, Theme, tokens::Tokens,
};
use desktop_state::{AppState, DeleteWorktreeOptions, Popup};
use gpui_kit::{
    ClickEvent, Context, Div, FocusHandle, IntoElement, ParentElement, Render, SharedString,
    Styled, Task, Window, div,
};

use super::{
    DialogShell, PopupDialog,
    discard_changes::{Progress, dismissal_while, skip_checkbox},
    parts::{enabled_when, paragraph, reference, words},
};

pub(super) fn worktree_name(path: &Path) -> String {
    path.file_name()
        .map_or_default(|name| name.to_string_lossy().into_owned())
}

pub(super) fn named(lead: &'static str, name: &str, tail: &'static str, tokens: &Tokens) -> Div {
    let (suffix, rest) = match tail.strip_prefix(['?', '.']) {
        Some(rest) => (tail.chars().next(), rest),
        None => (None, tail),
    };
    let reference = div()
        .flex()
        .flex_row()
        .items_end()
        .min_w_0()
        .child(reference(name.to_owned(), tokens))
        .children(suffix.map(|suffix| SharedString::from(suffix.to_string())));
    paragraph(tokens)
        .children(words(lead))
        .child(reference)
        .children(words(rest))
}

pub(crate) struct DeleteWorktreeDialog {
    shell: DialogShell,
    path: PathBuf,
    options: DeleteWorktreeOptions,
    skip: CheckboxValue,
    progress: Progress,
    ok_focus: FocusHandle,
    deleting: Option<Task<()>>,
}

impl DeleteWorktreeDialog {
    pub(crate) fn new(
        popup: Popup,
        path: PathBuf,
        options: DeleteWorktreeOptions,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        Self {
            shell: DialogShell::new(popup, cx),
            path,
            options,
            skip: CheckboxValue::Off,
            progress: Progress::Idle,
            ok_focus: cx.focus_handle(),
            deleting: None,
        }
    }

    fn delete(&mut self, cx: &mut Context<'_, Self>) {
        if self.progress == Progress::Running {
            return;
        }
        let path = self.path.clone();
        let options = self.options.clone();
        let is_asking = self.skip != CheckboxValue::On;
        let is_missing = self.options.is_missing();
        let task = AppState::global(cx).update(cx, |state, cx| {
            if !is_missing {
                state.set_confirm_worktree_removal(is_asking, cx);
            }
            state.delete_worktree(path, options, cx)
        });
        self.progress = Progress::Running;
        cx.notify();
        self.deleting = Some(cx.spawn(async move |this, cx| {
            task.await;
            this.update(cx, |this, cx| this.shell.dismiss(cx)).ok();
        }));
    }
}

impl PopupDialog for DeleteWorktreeDialog {
    fn shell_mut(&mut self) -> &mut DialogShell {
        &mut self.shell
    }

    fn focus_default(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.ok_focus.focus(window, cx);
    }
}

impl Render for DeleteWorktreeDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let tokens = Theme::tokens(cx);
        let name = worktree_name(&self.path);
        let is_missing = self.options.is_missing();
        let (title, ok_text) = if is_missing {
            ("Remove missing worktree", "Remove")
        } else {
            ("Delete worktree", "Delete")
        };
        let message = if is_missing {
            named(
                "The folder for the worktree",
                &name,
                "no longer exists. Remove it from this repository?",
                tokens,
            )
        } else {
            named(
                "Are you sure you want to delete the worktree",
                &name,
                "?",
                tokens,
            )
        };
        let availability = enabled_when(self.progress == Progress::Idle);
        let footer = OkCancelButtonGroup::new()
            .action(OkAction::Destructive)
            .ok_text(ok_text)
            .ok_availability(availability)
            .cancel_availability(availability)
            .default_focus(&self.ok_focus)
            .on_ok(cx.listener(|this, _: &ClickEvent, _, cx| this.delete(cx)))
            .on_cancel(self.shell.cancellation());
        let checkbox = (!is_missing).then(|| {
            skip_checkbox(
                "delete-worktree-skip",
                self.skip,
                cx,
                |this: &mut Self, value| this.skip = value,
            )
        });
        self.shell
            .dialog("delete-worktree", title)
            .kind(DialogKind::Warning)
            .dismissal(dismissal_while(self.progress))
            .on_submit(super::action(cx, |this, _, cx| this.delete(cx)))
            .child(message)
            .children(checkbox)
            .footer(footer)
    }
}
