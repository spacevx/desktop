use desktop_kit::{LinkButton, icons::octicons, tokens::Tokens};
use desktop_state::{
    AppState, Banner, CherryPickBanner, CherryPickUndo, RepositoryState,
    cherry_pick_conflicts_message, cherry_pick_undone_message, successful_cherry_pick_message,
};
use gpui_kit::{AnyElement, App, IntoElement, ParentElement, Styled, div};

use super::merge::{conflicts_row, glyph, message};

fn undo(banner: &Banner, undo: &CherryPickUndo, cx: &mut App) {
    let app_state = AppState::global(cx);
    app_state.update(cx, |state, cx| state.dismiss_banner(banner, cx));
    let repository = app_state.read(cx).selected_repository().cloned();
    if let Some(repository) = repository {
        let undo = undo.clone();
        repository.update(cx, |repository: &mut RepositoryState, cx| {
            repository.undo_cherry_pick(undo, cx);
        });
    }
}

fn undo_button(banner: &CherryPickBanner, undo_info: Option<&CherryPickUndo>) -> AnyElement {
    let shown = Banner::CherryPick(banner.clone());
    let undo_info = undo_info.cloned();
    LinkButton::new("undo-cherry-pick", "Undo")
        .on_click(move |_event, _window, cx| match &undo_info {
            Some(undo_info) => undo(&shown, undo_info, cx),
            None => log::error!("There is no undo information for this cherry-pick"),
        })
        .into_any_element()
}

pub(super) fn children(banner: &CherryPickBanner, tokens: &Tokens) -> Vec<AnyElement> {
    match banner {
        CherryPickBanner::Successful {
            target_branch_name,
            count,
            undo,
        } => vec![
            glyph(octicons::CHECK_CIRCLE_FILL, tokens.color_new, tokens),
            div()
                .flex()
                .flex_row()
                .items_center()
                .min_w_0()
                .gap(tokens.spacing_half)
                .pr(tokens.spacing_half)
                .child(message(&successful_cherry_pick_message(
                    *count,
                    target_branch_name,
                )))
                .child(undo_button(banner, undo.as_deref()))
                .into_any_element(),
        ],
        CherryPickBanner::Undone {
            target_branch_name,
            count,
        } => vec![
            glyph(octicons::CHECK_CIRCLE_FILL, tokens.color_new, tokens),
            div()
                .min_w_0()
                .pr(tokens.spacing_half)
                .child(message(&cherry_pick_undone_message(
                    *count,
                    target_branch_name,
                )))
                .into_any_element(),
        ],
        CherryPickBanner::ConflictsFound { target_branch_name } => {
            conflicts_row(&cherry_pick_conflicts_message(target_branch_name), tokens)
        }
    }
}
