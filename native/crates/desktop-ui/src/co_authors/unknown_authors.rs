use desktop_kit::{
    DefaultAction, DialogKind, OkAction, OkCancelButtonGroup, Theme,
    tokens::{coauthors as metrics, layout},
};
use desktop_state::{
    AppState, ForcePushCheck, OperationPopup, Popup, UnknownCoAuthorsRequest,
    UnknownCoAuthorsTarget,
};
use gpui_kit::{
    App, ClickEvent, Context, FocusHandle, InteractiveElement, IntoElement, ParentElement, Render,
    StatefulInteractiveElement, Styled, Window, div,
};

use crate::{
    changes::continue_commit,
    dialogs::{DialogShell, PopupDialog, parts::reference},
};

const TITLE: &str = "Unknown co-authors";
const COMMIT_ANYWAY: &str = "Commit anyway";
const LISTED_WARNING: &str = "These users weren't found and won't be added as co-authors of this commit. Are you sure you want to commit?";

fn counted_warning(count: usize) -> String {
    format!(
        "{count} users weren't found and won't be added as co-authors of this commit. Are you sure you want to commit?"
    )
}

fn is_squash_message(popup: &Popup) -> bool {
    matches!(
        popup,
        Popup::Operation(operation) if matches!(operation.as_ref(), OperationPopup::SquashMessage(_))
    )
}

fn dismiss_squash_messages(cx: &mut App) {
    AppState::global(cx).update(cx, |state, cx| {
        let shown: Vec<Popup> = state
            .popups()
            .iter()
            .filter(|popup| is_squash_message(popup))
            .cloned()
            .collect();
        for popup in &shown {
            state.dismiss_popup(popup, cx);
        }
    });
}

pub(crate) struct UnknownCoAuthorsDialog {
    shell: DialogShell,
    request: UnknownCoAuthorsRequest,
    cancel_focus: FocusHandle,
}

impl UnknownCoAuthorsDialog {
    pub(crate) fn new(
        popup: Popup,
        request: UnknownCoAuthorsRequest,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        Self {
            shell: DialogShell::new(popup, cx),
            request,
            cancel_focus: cx.focus_handle(),
        }
    }

    fn commit_anyway(&mut self, cx: &mut Context<'_, Self>) {
        self.shell.dismiss(cx);
        let Some(repository) = AppState::global(cx).read(cx).selected_repository().cloned() else {
            return;
        };
        match &self.request.target {
            UnknownCoAuthorsTarget::Changes => continue_commit(&repository, cx),
            UnknownCoAuthorsTarget::Squash(plan) => {
                dismiss_squash_messages(cx);
                let plan = plan.as_ref().clone();
                repository.update(cx, |repository, cx| {
                    repository.squash(plan, ForcePushCheck::Ask, cx);
                });
            }
        }
    }

    fn author_list(&self, cx: &Context<'_, Self>) -> impl IntoElement + use<> {
        let tokens = Theme::tokens(cx);
        div()
            .id("unknown-co-authors-list")
            .flex()
            .flex_col()
            .items_start()
            .my(tokens.spacing)
            .max_h(metrics::UNKNOWN_AUTHORS_LIST_MAXIMUM_HEIGHT)
            .overflow_y_scroll()
            .children(
                self.request
                    .usernames
                    .iter()
                    .map(|username| reference(username.clone(), tokens)),
            )
    }
}

impl PopupDialog for UnknownCoAuthorsDialog {
    fn shell_mut(&mut self) -> &mut DialogShell {
        &mut self.shell
    }

    fn focus_default(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.cancel_focus.focus(window, cx);
    }
}

impl Render for UnknownCoAuthorsDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let count = self.request.usernames.len();
        let is_listed = count <= metrics::UNKNOWN_AUTHORS_MAXIMUM_LISTED;
        let footer = OkCancelButtonGroup::new()
            .action(OkAction::Destructive)
            .ok_text(COMMIT_ANYWAY)
            .default_focus(&self.cancel_focus)
            .on_ok(cx.listener(|this, _: &ClickEvent, _, cx| this.commit_anyway(cx)))
            .on_cancel(self.shell.cancellation());
        let dialog = self
            .shell
            .dialog("unknown-authors", TITLE)
            .kind(DialogKind::Warning)
            .default_action(DefaultAction::Dismiss)
            .width(layout::DIALOG_MAXIMUM_WIDTH);
        let dialog = if is_listed {
            dialog
                .child(div().child(LISTED_WARNING))
                .child(self.author_list(cx))
        } else {
            dialog.child(div().child(counted_warning(count)))
        };
        dialog.footer(footer)
    }
}
