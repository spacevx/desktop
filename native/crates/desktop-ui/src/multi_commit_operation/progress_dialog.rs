use desktop_kit::{
    DialogDismissal, Theme,
    icons::{icon, octicons},
    tokens::{Tokens, cherry_pick as metrics},
};
use desktop_models::MultiCommitOperationProgress;
use desktop_state::{Popup, RepositoryState, progress_position, progress_title};
use gpui_kit::{
    Context, Div, FontWeight, IntoElement, ParentElement, Render, Styled, Window, div, relative,
};

use crate::dialogs::{DialogShell, PopupDialog};

pub(crate) struct ProgressDialog {
    shell: DialogShell,
    repository: gpui_kit::Entity<RepositoryState>,
}

#[expect(
    clippy::as_conversions,
    clippy::cast_possible_truncation,
    reason = "a progress fraction is clamped between zero and one, which an f32 represents"
)]
const fn fraction(value: f64) -> f32 {
    value.clamp(0.0, 1.0) as f32
}

fn progress_bar(value: f64, tokens: &Tokens) -> Div {
    div()
        .w_full()
        .h(metrics::PROGRESS_HEIGHT)
        .mb(tokens.spacing)
        .bg(tokens.box_alt_background_color)
        .child(
            div()
                .h_full()
                .w(relative(fraction(value)))
                .bg(tokens.dialog_progress_background),
        )
}

fn details(progress: &MultiCommitOperationProgress, tokens: &Tokens) -> Div {
    let circle = div()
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
        );
    let summary = div()
        .flex()
        .flex_col()
        .min_w_0()
        .pl(tokens.spacing)
        .child(
            div()
                .font_weight(FontWeight::BOLD)
                .child(progress_position(progress)),
        )
        .child(div().child(progress.current_commit_summary.clone()));
    div()
        .flex()
        .flex_row()
        .pt(tokens.spacing)
        .pb(tokens.spacing_double)
        .child(circle)
        .child(summary)
}

impl ProgressDialog {
    pub(crate) fn new(
        popup: Popup,
        repository: gpui_kit::Entity<RepositoryState>,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        cx.observe(&repository, |_, _, cx| cx.notify()).detach();
        Self {
            shell: DialogShell::new(popup, cx),
            repository,
        }
    }
}

impl PopupDialog for ProgressDialog {
    fn shell_mut(&mut self) -> &mut DialogShell {
        &mut self.shell
    }

    fn focus_default(&mut self, _window: &mut Window, _cx: &mut Context<'_, Self>) {}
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
                    .child(progress_bar(value, tokens))
                    .children(progress.map(|progress| details(&progress, tokens))),
            )
    }
}
