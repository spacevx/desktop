use desktop_kit::{
    OkCancelButtonGroup, Theme,
    tokens::{Tokens, branches as metrics},
};
use desktop_models::{Branch, BranchName};
use desktop_state::Popup;
use gpui_kit::{
    ClickEvent, Context, Div, Entity, FocusHandle, IntoElement, ParentElement, Render, Window,
    base::input::InputState,
};

use super::{
    ref_name::{ref_name_box, ref_name_input, sanitized_value, warning_row},
    selected_repository,
};
use crate::dialogs::{
    DialogShell, PopupDialog, action,
    parts::{enabled_when, paragraph, reference, words},
};

pub(crate) struct RenameBranchDialog {
    shell: DialogShell,
    branch: Branch,
    name: Entity<InputState>,
    close_focus: FocusHandle,
}

fn tracking_warning(upstream: &str, tokens: &Tokens) -> Div {
    let message = paragraph(tokens)
        .children(words("This branch is tracking"))
        .child(reference(upstream.to_owned(), tokens))
        .children(words(
            "and renaming this branch will not change the branch name on the remote.",
        ));
    warning_row(message, tokens)
}

impl RenameBranchDialog {
    pub(crate) fn new(
        popup: Popup,
        branch: Branch,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let name = ref_name_input(branch.name.as_str(), window, cx);
        cx.observe(&name, |_, _, cx| cx.notify()).detach();
        Self {
            shell: DialogShell::new(popup, cx),
            branch,
            name,
            close_focus: cx.focus_handle(),
        }
    }

    fn new_name(&self, cx: &Context<'_, Self>) -> Option<BranchName> {
        BranchName::new(&sanitized_value(&self.name, cx)).ok()
    }

    fn rename(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) {
        let (Some(new_name), Some(repository)) = (self.new_name(cx), selected_repository(cx))
        else {
            return;
        };
        let branch = self.branch.clone();
        repository
            .update(cx, |repository, cx| {
                repository.rename_branch(branch, new_name, cx)
            })
            .detach();
        self.shell.dismiss(cx);
    }
}

impl PopupDialog for RenameBranchDialog {
    fn shell_mut(&mut self) -> &mut DialogShell {
        &mut self.shell
    }

    fn focus_default(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.close_focus.focus(window, cx);
    }
}

impl Render for RenameBranchDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let tokens = Theme::tokens(cx);
        let can_rename = self.new_name(cx).is_some();
        let footer = OkCancelButtonGroup::new()
            .ok_text(format!("Rename {}", self.branch.name.as_str()))
            .ok_availability(enabled_when(can_rename))
            .on_ok(cx.listener(|this, _: &ClickEvent, window, cx| this.rename(window, cx)))
            .on_cancel(self.shell.cancellation());
        let warning = self
            .branch
            .upstream
            .as_ref()
            .map(|upstream| tracking_warning(upstream.as_str(), tokens));
        self.shell
            .dialog("rename-branch", "Rename branch")
            .close_button_focus(&self.close_focus)
            .width(metrics::RENAME_BRANCH_DIALOG_WIDTH)
            .on_submit(action(cx, Self::rename))
            .children(warning)
            .child(ref_name_box("rename-branch-name", &self.name, tokens, cx))
            .footer(footer)
    }
}
