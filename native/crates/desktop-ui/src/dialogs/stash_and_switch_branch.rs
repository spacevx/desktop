use desktop_kit::{
    OkCancelButtonGroup, RadioButton, RadioGroup, RadioSelection, Theme,
    icons::{icon, octicons},
    tokens::stash as metrics,
};
use desktop_models::Branch;
use desktop_state::{AppState, Popup, RepositoryState, Tip, UncommittedChangesStrategy};
use gpui_kit::{
    AnyElement, App, ClickEvent, Context, Entity, FocusHandle, IntoElement, ParentElement, Render,
    Styled, Window, div,
};

use super::{DialogShell, PopupDialog};

const OPTIONS: [UncommittedChangesStrategy; 2] = [
    UncommittedChangesStrategy::StashOnCurrentBranch,
    UncommittedChangesStrategy::MoveToNewBranch,
];

pub(crate) struct StashAndSwitchBranchDialog {
    shell: DialogShell,
    branch: Branch,
    current_branch_name: String,
    selected: UncommittedChangesStrategy,
    ok_focus: FocusHandle,
}

fn selected_repository(cx: &App) -> Option<Entity<RepositoryState>> {
    AppState::global(cx).read(cx).selected_repository().cloned()
}

fn has_associated_stash(cx: &App) -> bool {
    selected_repository(cx).is_some_and(|repository| repository.read(cx).stash().entry().is_some())
}

impl StashAndSwitchBranchDialog {
    pub(crate) fn new(popup: Popup, branch: Branch, cx: &mut Context<'_, Self>) -> Self {
        let current_branch_name = selected_repository(cx)
            .and_then(|repository| match repository.read(cx).tip() {
                Tip::Valid(branch) => Some(branch.name.as_str().to_owned()),
                Tip::Unknown | Tip::Unborn { .. } | Tip::Detached { .. } => None,
            })
            .unwrap_or_default();
        Self {
            shell: DialogShell::new(popup, cx),
            branch,
            current_branch_name,
            selected: UncommittedChangesStrategy::StashOnCurrentBranch,
            ok_focus: cx.focus_handle(),
        }
    }

    fn switch(&mut self, cx: &mut Context<'_, Self>) {
        let Some(repository) = selected_repository(cx) else {
            self.shell.dismiss(cx);
            return;
        };
        let branch = self.branch.clone();
        self.shell.dismiss(cx);
        if self.selected == UncommittedChangesStrategy::StashOnCurrentBranch
            && has_associated_stash(cx)
        {
            let branch = Some(Box::new(branch));
            AppState::global(cx).update(cx, |state, cx| {
                state.show_popup(Popup::ConfirmOverwriteStash { branch }, cx);
            });
            return;
        }
        let strategy = Some(self.selected);
        repository.update(cx, |repository, cx| {
            repository.checkout_branch_with(branch, strategy, cx);
        });
    }

    fn option(&self, strategy: UncommittedChangesStrategy, cx: &Context<'_, Self>) -> RadioButton {
        let (id, title, description) = match strategy {
            UncommittedChangesStrategy::StashOnCurrentBranch => (
                "stash-on-current-branch",
                format!("Leave my changes on {}", self.current_branch_name),
                "Your in-progress work will be stashed on this branch for you to return to later",
            ),
            UncommittedChangesStrategy::MoveToNewBranch
            | UncommittedChangesStrategy::AskForConfirmation => (
                "move-to-new-branch",
                format!("Bring my changes to {}", self.branch.name.as_str()),
                "Your in-progress work will follow you to the new branch",
            ),
        };
        let selection = if self.selected == strategy {
            RadioSelection::Selected
        } else {
            RadioSelection::Unselected
        };
        let dialog = cx.weak_entity();
        RadioButton::new(id, title)
            .description(description)
            .selection(selection)
            .on_select(move |_window, cx| {
                dialog
                    .update(cx, |this, cx| {
                        this.selected = strategy;
                        cx.notify();
                    })
                    .ok();
            })
    }

    fn overwrite_warning(&self, cx: &App) -> Option<AnyElement> {
        let is_shown = self.selected == UncommittedChangesStrategy::StashOnCurrentBranch
            && has_associated_stash(cx);
        let tokens = Theme::tokens(cx);
        is_shown.then(|| {
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(tokens.spacing)
                .child(
                    icon(octicons::ALERT, metrics::STASH_WARNING_ICON_HEIGHT)
                        .text_color(tokens.dialog_warning_color),
                )
                .child("Your current stash will be overwritten by creating a new stash")
                .into_any_element()
        })
    }
}

impl PopupDialog for StashAndSwitchBranchDialog {
    fn shell_mut(&mut self) -> &mut DialogShell {
        &mut self.shell
    }

    fn focus_default(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.ok_focus.focus(window, cx);
    }
}

impl Render for StashAndSwitchBranchDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let footer = OkCancelButtonGroup::new()
            .ok_text("Switch branch")
            .default_focus(&self.ok_focus)
            .on_ok(cx.listener(|this, _: &ClickEvent, _, cx| this.switch(cx)))
            .on_cancel(self.shell.cancellation());
        let options = OPTIONS
            .iter()
            .fold(RadioGroup::new("stash-action"), |group, strategy| {
                group.button(self.option(*strategy, cx))
            });
        self.shell
            .dialog("stash-changes", "Switch branch")
            .width(metrics::STASH_CHANGES_DIALOG_WIDTH)
            .on_submit(super::action(cx, |this, _, cx| this.switch(cx)))
            .child("You have changes on this branch. What would you like to do with them?")
            .child(options)
            .children(self.overwrite_warning(cx))
            .footer(footer)
    }
}
