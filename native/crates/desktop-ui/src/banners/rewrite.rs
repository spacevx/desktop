use desktop_kit::{
    LinkButton,
    icons::{icon, octicons},
    tokens::{Tokens, merge as metrics},
};
use desktop_state::{AppState, Banner, RewriteBanner, UndoPoint};
use gpui_kit::{AnyElement, App, IntoElement, ParentElement, SharedString, Styled, div};

const UNDO: &str = "Undo";

fn undo(banner: &RewriteBanner, point: &UndoPoint, cx: &mut App) {
    let app_state = AppState::global(cx);
    let shown = Banner::CommitsRewritten(banner.clone());
    app_state.update(cx, |state, cx| state.dismiss_banner(&shown, cx));
    let Some(repository) = app_state.read(cx).selected_repository().cloned() else {
        return;
    };
    repository.update(cx, |repository, cx| repository.undo_rewrite(point, cx));
}

fn undo_button(banner: &RewriteBanner) -> Option<AnyElement> {
    let point = banner.undo()?.clone();
    let banner = banner.clone();
    Some(
        LinkButton::new("undo-rewrite", UNDO)
            .on_click(move |_event, _window, cx| undo(&banner, &point, cx))
            .into_any_element(),
    )
}

pub(super) fn children(banner: &RewriteBanner, tokens: &Tokens) -> Vec<AnyElement> {
    let glyph = div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .mr(tokens.spacing)
        .child(
            icon(octicons::CHECK_CIRCLE_FILL, metrics::BANNER_ICON_HEIGHT)
                .text_color(tokens.color_new),
        );
    let message = div()
        .flex()
        .flex_row()
        .items_center()
        .min_w_0()
        .gap(tokens.spacing_half)
        .pr(tokens.spacing_half)
        .child(
            div()
                .min_w_0()
                .truncate()
                .child(SharedString::from(banner.message())),
        )
        .children(undo_button(banner));
    vec![glyph.into_any_element(), message.into_any_element()]
}
