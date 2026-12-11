use desktop_kit::{
    Checkbox, CheckboxValue, DialogKind, OkAction, OkCancelButtonGroup, Theme,
    tokens::{Tokens, typography},
};
use desktop_state::{AppState, Confirmation, Popup, RepositoryState};
use gpui_kit::{
    ClickEvent, Context, Div, FocusHandle, IntoElement, ParentElement, Render, SharedString,
    Styled, Window, div,
};

use crate::dialogs::{DialogShell, PopupDialog, action};

const TITLE: &str = "Are you sure you want to force push?";
const DO_NOT_SHOW_AGAIN: &str = "Do not show this message again";
const REWRITE: &str = "A force push will rewrite history on";
const COLLABORATORS: &str = "Any collaborators working on this branch will need to reset their own local branch to match the history of the remote.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Progress {
    Idle,
    Pushing,
}

pub(crate) struct ConfirmForcePushDialog {
    shell: DialogShell,
    upstream_branch: SharedString,
    confirmation: CheckboxValue,
    progress: Progress,
    default_focus: FocusHandle,
}

fn reference(text: SharedString, tokens: &Tokens) -> Div {
    div()
        .px(tokens.path_segment_padding)
        .rounded(tokens.border_radius)
        .bg(tokens.path_segment_background)
        .font_family(typography::MONOSPACE_FAMILY)
        .child(text)
}

impl ConfirmForcePushDialog {
    pub(crate) fn new(popup: Popup, upstream_branch: String, cx: &mut Context<'_, Self>) -> Self {
        Self {
            shell: DialogShell::new(popup, cx),
            upstream_branch: SharedString::from(upstream_branch),
            confirmation: CheckboxValue::Off,
            progress: Progress::Idle,
            default_focus: cx.focus_handle(),
        }
    }

    fn force_push(&mut self, cx: &mut Context<'_, Self>) {
        if self.progress == Progress::Pushing {
            return;
        }
        self.progress = Progress::Pushing;
        let is_asking = self.confirmation != CheckboxValue::On;
        let app_state = AppState::global(cx);
        app_state.update(cx, |state, cx| {
            state.set_confirmation(Confirmation::ForcePush, is_asking, cx);
        });
        let repository = app_state.read(cx).selected_repository().cloned();
        self.shell.dismiss(cx);
        if let Some(repository) = repository {
            repository.update(cx, RepositoryState::force_push);
        }
    }

    fn toggle(&mut self, cx: &mut Context<'_, Self>) {
        self.confirmation = match self.confirmation {
            CheckboxValue::On => CheckboxValue::Off,
            CheckboxValue::Off | CheckboxValue::Mixed => CheckboxValue::On,
        };
        cx.notify();
    }
}

impl PopupDialog for ConfirmForcePushDialog {
    fn shell_mut(&mut self) -> &mut DialogShell {
        &mut self.shell
    }

    fn focus_default(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.default_focus.focus(window, cx);
    }
}

impl Render for ConfirmForcePushDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let tokens = Theme::tokens(cx);
        let entity = cx.weak_entity();
        let checkbox = Checkbox::new("confirm-force-push-do-not-show-again", DO_NOT_SHOW_AGAIN)
            .value(self.confirmation)
            .on_change(move |_value, _window, cx| {
                entity.update(cx, ConfirmForcePushDialog::toggle).ok();
            });
        let footer = OkCancelButtonGroup::new()
            .action(OkAction::Destructive)
            .ok_text("I'm sure")
            .default_focus(&self.default_focus)
            .on_ok(cx.listener(|this, _: &ClickEvent, _, cx| this.force_push(cx)))
            .on_cancel(self.shell.cancellation());
        let words = REWRITE
            .split_whitespace()
            .map(|word| div().child(SharedString::new_static(word)));
        let rest = COLLABORATORS
            .split_whitespace()
            .map(|word| div().child(SharedString::new_static(word)));
        self.shell
            .dialog("confirm-force-push", TITLE)
            .kind(DialogKind::Warning)
            .on_submit(action(cx, |this, _, cx| this.force_push(cx)))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .items_center()
                    .gap_x(tokens.spacing_third)
                    .children(words)
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .child(reference(self.upstream_branch.clone(), tokens))
                            .child("."),
                    )
                    .children(rest),
            )
            .child(div().flex().child(checkbox))
            .footer(footer)
    }
}
