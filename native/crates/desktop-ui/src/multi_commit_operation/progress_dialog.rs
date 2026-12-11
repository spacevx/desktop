use desktop_git::format_rebase_value;
use desktop_kit::{
    DialogDismissal, Theme,
    icons::{icon, octicons},
    tokens::{Tokens, dialogs, merge as metrics},
};
use desktop_models::MultiCommitOperationProgress;
use desktop_state::{Popup, RepositoryState, progress_position, progress_title};
use gpui_kit::{
    Context, Div, Entity, FocusHandle, FontWeight, InteractiveElement, IntoElement, ParentElement,
    Render, Styled, Subscription, Window, div, relative,
};

use crate::dialogs::{DialogShell, PopupDialog};

pub(crate) struct ProgressDialog {
    shell: DialogShell,
    repository: Entity<RepositoryState>,
    focus: FocusHandle,
    _subscription: Subscription,
}

#[expect(
    clippy::as_conversions,
    clippy::cast_possible_truncation,
    reason = "a progress fraction is clamped between zero and one, which an f32 represents"
)]
fn fraction(value: f64) -> f32 {
    format_rebase_value(value) as f32
}

fn progress_bar(value: f64, tokens: &Tokens) -> Div {
    div()
        .w_full()
        .h(dialogs::PROGRESS_HEIGHT)
        .mb(tokens.spacing)
        .bg(tokens.box_alt_background_color)
        .child(
            div()
                .h_full()
                .w(relative(fraction(value)))
                .bg(tokens.dialog_progress_background),
        )
}

fn green_circle(tokens: &Tokens) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(metrics::GREEN_CIRCLE_SIZE)
        .rounded_full()
        .bg(tokens.color_new)
        .child(
            icon(octicons::CHECK, metrics::GREEN_CIRCLE_ICON_HEIGHT)
                .text_color(tokens.background_color),
        )
}

fn details(progress: &MultiCommitOperationProgress, tokens: &Tokens) -> Div {
    div()
        .flex()
        .flex_row()
        .pt(tokens.spacing)
        .pb(tokens.spacing_double)
        .child(green_circle(tokens))
        .child(
            div()
                .flex()
                .flex_col()
                .min_w_0()
                .pl(tokens.spacing)
                .child(
                    div()
                        .font_weight(FontWeight::BOLD)
                        .child(progress_position(progress)),
                )
                .child(
                    div()
                        .truncate()
                        .child(progress.current_commit_summary.clone()),
                ),
        )
}

impl ProgressDialog {
    pub(crate) fn new(
        popup: Popup,
        repository: Entity<RepositoryState>,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        Self {
            shell: DialogShell::new(popup, cx),
            _subscription: cx.observe(&repository, |_, _, cx| cx.notify()),
            repository,
            focus: cx.focus_handle(),
        }
    }
}

impl PopupDialog for ProgressDialog {
    fn shell_mut(&mut self) -> &mut DialogShell {
        &mut self.shell
    }

    fn focus_default(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.focus.focus(window, cx);
    }
}

impl Render for ProgressDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let tokens = Theme::tokens(cx);
        let repository = self.repository.read(cx);
        let operation = repository
            .multi_commit_operation()
            .map_or("Operation", |state| state.kind().label());
        let progress = repository.operation_progress().cloned();
        let value = progress
            .as_ref()
            .map_or(0.0, |progress| progress.step.value);
        self.shell
            .dialog("multi-commit-progress", progress_title(operation))
            .dismissal(DialogDismissal::Disabled)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .track_focus(&self.focus)
                    .child(progress_bar(value, tokens))
                    .children(progress.map(|progress| details(&progress, tokens))),
            )
    }
}
