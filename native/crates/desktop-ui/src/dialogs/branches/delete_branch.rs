use desktop_kit::{
    Checkbox, CheckboxValue, DialogKind, OkAction, OkCancelButtonGroup, Theme, tokens::Tokens,
};
use desktop_models::Branch;
use desktop_state::{Popup, RemoteBranchPresence, UpstreamDeletion};
use gpui_kit::{
    ClickEvent, Context, Div, FocusHandle, FontWeight, IntoElement, ParentElement, Render, Styled,
    Task, Window, div,
};

use super::selected_repository;
use crate::dialogs::{
    DialogShell, PopupDialog, action,
    discard_changes::{Progress, dismissal_while},
    parts::{enabled_when, paragraph, reference, words},
};

fn question(prefix: &'static str, name: &str, tokens: &Tokens) -> Div {
    paragraph(tokens).children(words(prefix)).child(
        div()
            .flex()
            .flex_row()
            .child(reference(name.to_owned(), tokens))
            .child("?"),
    )
}

fn footer(progress: Progress, cancel_focus: &FocusHandle) -> OkCancelButtonGroup {
    let availability = enabled_when(progress == Progress::Idle);
    OkCancelButtonGroup::new()
        .action(OkAction::Destructive)
        .ok_text("Delete")
        .ok_availability(availability)
        .cancel_availability(availability)
        .default_focus(cancel_focus)
}

pub(crate) struct DeleteBranchDialog {
    shell: DialogShell,
    branch: Branch,
    remote: RemoteBranchPresence,
    include_remote: CheckboxValue,
    progress: Progress,
    cancel_focus: FocusHandle,
    deleting: Option<Task<()>>,
}

impl DeleteBranchDialog {
    pub(crate) fn new(
        popup: Popup,
        branch: Branch,
        remote: RemoteBranchPresence,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        Self {
            shell: DialogShell::new(popup, cx),
            branch,
            remote,
            include_remote: CheckboxValue::Off,
            progress: Progress::Idle,
            cancel_focus: cx.focus_handle(),
            deleting: None,
        }
    }

    fn is_asking_about_remote(&self) -> bool {
        self.remote == RemoteBranchPresence::Exists && self.branch.upstream_remote_name().is_some()
    }

    fn delete(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) {
        let Some(repository) = selected_repository(cx).filter(|_| self.progress == Progress::Idle)
        else {
            return;
        };
        let upstream = if self.is_asking_about_remote() && self.include_remote == CheckboxValue::On
        {
            UpstreamDeletion::Delete
        } else {
            UpstreamDeletion::Keep
        };
        let branch = self.branch.clone();
        let task = repository.update(cx, |repository, cx| {
            repository.delete_branch(branch, upstream, cx)
        });
        self.progress = Progress::Running;
        cx.notify();
        self.deleting = Some(cx.spawn(async move |this, cx| {
            task.await;
            this.update(cx, |this, cx| this.shell.dismiss(cx)).ok();
        }));
    }

    fn remote_choice(&self, tokens: &Tokens, cx: &Context<'_, Self>) -> Div {
        let dialog = cx.weak_entity();
        let checkbox = Checkbox::new(
            "delete-branch-include-remote",
            "Yes, delete this branch on the remote",
        )
        .value(self.include_remote)
        .on_change(move |value, _window, cx| {
            dialog
                .update(cx, |this, cx| {
                    this.include_remote = value;
                    cx.notify();
                })
                .ok();
        });
        div()
            .flex()
            .flex_col()
            .gap(tokens.spacing)
            .child(
                div()
                    .font_weight(FontWeight(f32::from(tokens.font_weight_semibold)))
                    .child("The branch also exists on the remote, do you wish to delete it there as well?"),
            )
            .child(checkbox)
    }
}

impl PopupDialog for DeleteBranchDialog {
    fn shell_mut(&mut self) -> &mut DialogShell {
        &mut self.shell
    }

    fn focus_default(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.cancel_focus.focus(window, cx);
    }
}

impl Render for DeleteBranchDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let tokens = Theme::tokens(cx);
        let footer = footer(self.progress, &self.cancel_focus)
            .on_ok(cx.listener(|this, _: &ClickEvent, window, cx| this.delete(window, cx)))
            .on_cancel(self.shell.cancellation());
        let remote = self
            .is_asking_about_remote()
            .then(|| self.remote_choice(tokens, cx));
        self.shell
            .dialog("delete-branch", "Delete branch")
            .kind(DialogKind::Warning)
            .dismissal(dismissal_while(self.progress))
            .on_submit(action(cx, Self::delete))
            .child(question("Delete branch", self.branch.name.as_str(), tokens))
            .child("This action cannot be undone.")
            .children(remote)
            .footer(footer)
    }
}

pub(crate) struct DeleteRemoteBranchDialog {
    shell: DialogShell,
    branch: Branch,
    progress: Progress,
    cancel_focus: FocusHandle,
    deleting: Option<Task<()>>,
}

impl DeleteRemoteBranchDialog {
    pub(crate) fn new(popup: Popup, branch: Branch, cx: &mut Context<'_, Self>) -> Self {
        Self {
            shell: DialogShell::new(popup, cx),
            branch,
            progress: Progress::Idle,
            cancel_focus: cx.focus_handle(),
            deleting: None,
        }
    }

    fn delete(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) {
        let Some(repository) = selected_repository(cx).filter(|_| self.progress == Progress::Idle)
        else {
            return;
        };
        let branch = self.branch.clone();
        let task = repository.update(cx, |repository, cx| {
            repository.delete_branch(branch, UpstreamDeletion::Keep, cx)
        });
        self.progress = Progress::Running;
        cx.notify();
        self.deleting = Some(cx.spawn(async move |this, cx| {
            task.await;
            this.update(cx, |this, cx| this.shell.dismiss(cx)).ok();
        }));
    }
}

impl PopupDialog for DeleteRemoteBranchDialog {
    fn shell_mut(&mut self) -> &mut DialogShell {
        &mut self.shell
    }

    fn focus_default(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.cancel_focus.focus(window, cx);
    }
}

impl Render for DeleteRemoteBranchDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let tokens = Theme::tokens(cx);
        let footer = footer(self.progress, &self.cancel_focus)
            .on_ok(cx.listener(|this, _: &ClickEvent, window, cx| this.delete(window, cx)))
            .on_cancel(self.shell.cancellation());
        self.shell
            .dialog("delete-remote-branch", "Delete remote branch")
            .kind(DialogKind::Warning)
            .dismissal(dismissal_while(self.progress))
            .on_submit(action(cx, Self::delete))
            .child(question(
                "Delete remote branch",
                self.branch.name.as_str(),
                tokens,
            ))
            .child("This action cannot be undone.")
            .child("This branch does not exist locally. Deleting it may impact others collaborating on this branch.")
            .footer(footer)
    }
}
