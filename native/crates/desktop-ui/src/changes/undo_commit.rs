use std::{sync::Arc, time::SystemTime};

use desktop_kit::{
    Availability, Button, ButtonSize, Theme, TooltipDirection, TooltipExt, tokens::Tokens,
};
use desktop_models::Commit;
use desktop_state::{AppState, CommitMode, RepositoryState, relative_time};
use gpui_kit::{
    AnyElement, App, Entity, InteractiveElement, IntoElement, ParentElement, Role, SharedString,
    StatefulInteractiveElement, Styled, div, prelude::FluentBuilder,
};

const GROUP_LABEL: &str = "Undo commit";
const UNDO: &str = "Undo";
const DISABLED_TOOLTIP: &str = "Undo is disabled while the repository is being updated";

fn undoable_commit(repository: &RepositoryState) -> Option<Arc<Commit>> {
    if repository.is_rebase_in_progress() {
        return None;
    }
    let history = repository.history();
    let sha = history.local_commit_shas().first()?;
    let commit = history.commit(sha)?;
    let is_undoable = commit.tags.is_empty() && repository.commit_mode() == CommitMode::NewCommit;
    is_undoable.then(|| Arc::clone(commit))
}

fn undo(repository: &Entity<RepositoryState>, cx: &mut App) {
    let Some(commit) = undoable_commit(repository.read(cx)) else {
        return;
    };
    let commit = Commit::clone(&commit);
    AppState::global(cx).update(cx, |state, cx| {
        state.request_undo_commit(repository, commit, cx);
    });
}

fn commit_info(commit: &Commit, tokens: &Tokens) -> impl IntoElement {
    let ago = relative_time(commit.author.date, SystemTime::now()).text;
    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .py(tokens.spacing_half)
        .pl(tokens.spacing)
        .mr(tokens.spacing_half)
        .text_size(tokens.font_size_sm)
        .child(
            div()
                .truncate()
                .text_color(tokens.text_secondary_color)
                .child(SharedString::from(format!("Committed {ago}"))),
        )
        .child(
            div()
                .truncate()
                .child(SharedString::from(commit.summary.clone())),
        )
}

fn undo_button(repository: &Entity<RepositoryState>, is_busy: bool) -> Button {
    let target = repository.clone();
    let availability = if is_busy {
        Availability::Disabled
    } else {
        Availability::Enabled
    };
    Button::new("undo-commit-button", UNDO)
        .size(ButtonSize::Small)
        .availability(availability)
        .on_click(move |_, _, cx| undo(&target, cx))
}

pub(super) fn undo_commit_row(
    repository: &Entity<RepositoryState>,
    cx: &App,
) -> Option<AnyElement> {
    let state = repository.read(cx);
    let commit = undoable_commit(state)?;
    let tokens = Theme::tokens(cx);
    let is_busy = state.network_activity().is_some() || state.is_committing();
    let actions = div()
        .id("undo-commit-actions")
        .flex_none()
        .p(tokens.spacing)
        .pl_0()
        .child(undo_button(repository, is_busy))
        .when(is_busy, |actions| {
            actions.with_tooltip(DISABLED_TOOLTIP, TooltipDirection::North)
        });
    let row = div()
        .id("undo-commit")
        .role(Role::Group)
        .aria_label(GROUP_LABEL)
        .flex()
        .flex_row()
        .flex_none()
        .justify_between()
        .border_t(tokens.base_border.width)
        .border_color(tokens.base_border.color)
        .bg(tokens.box_alt_background_color)
        .child(commit_info(&commit, tokens))
        .child(actions);
    Some(row.into_any_element())
}
