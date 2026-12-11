mod file_list;
mod pane;

use desktop_kit::{
    Theme,
    icons::{custom, icon, octicons},
    style::{KitStyled, RingOffset},
    tokens::{Tokens, stash as metrics},
};
use desktop_state::RepositoryState;
use gpui_kit::{
    AnyElement, App, Entity, InteractiveElement, IntoElement, ParentElement, Pixels, Rgba, Styled,
    base, div, prelude::FluentBuilder,
};

pub(crate) use self::pane::StashPane;

const STASHED_CHANGES_LABEL: &str = "Stashed Changes";

#[derive(Clone, Copy)]
struct RowColors {
    background: Rgba,
    text: Rgba,
    icon: Rgba,
}

const fn row_colors(is_shown: bool, tokens: &Tokens) -> RowColors {
    if is_shown {
        RowColors {
            background: tokens.box_selected_active_background_color,
            text: tokens.box_selected_active_text_color,
            icon: tokens.box_selected_active_text_color,
        }
    } else {
        RowColors {
            background: tokens.secondary_button_background,
            text: tokens.secondary_button_text_color,
            icon: tokens.color_modified,
        }
    }
}

fn row_content(colors: RowColors, tokens: &Tokens) -> [AnyElement; 3] {
    [
        icon(custom::STASH, metrics::STASHED_CHANGES_ICON_HEIGHT)
            .text_color(colors.icon)
            .into_any_element(),
        div()
            .flex_1()
            .min_w_0()
            .mx(tokens.spacing_half)
            .truncate()
            .child(STASHED_CHANGES_LABEL)
            .into_any_element(),
        icon(
            octicons::CHEVRON_RIGHT,
            metrics::STASHED_CHANGES_CHEVRON_HEIGHT,
        )
        .text_color(colors.text)
        .into_any_element(),
    ]
}

pub(super) fn stashed_changes_row(
    repository: &Entity<RepositoryState>,
    cx: &App,
) -> Option<AnyElement> {
    let tokens = Theme::tokens(cx);
    let stash = repository.read(cx).stash();
    stash.entry()?;
    let is_shown = stash.is_shown();
    let colors = row_colors(is_shown, tokens);
    let background = colors.background;
    let hover_background = tokens.box_selected_background_color;
    let toggled = repository.clone();
    let button = base::Button::new("stashed-changes")
        .flex()
        .flex_row()
        .flex_none()
        .items_center()
        .w_full()
        .min_h(metrics::STASHED_CHANGES_ROW_MINIMUM_HEIGHT)
        .px(tokens.spacing)
        .border_t(tokens.base_border.width)
        .border_color(tokens.base_border.color)
        .bg(background)
        .text_color(colors.text)
        .text_size(tokens.font_size)
        .when(!is_shown, |button| {
            button
                .hover(|style| style.bg(hover_background))
                .focus(|style| style.bg(hover_background))
        })
        .focus_visible(|style| {
            style.focus_ring(tokens, RingOffset::Inside(Pixels::ZERO), background)
        })
        .accessibility_label(STASHED_CHANGES_LABEL)
        .on_click(move |_event, _window, cx| {
            toggled.update(cx, RepositoryState::toggle_stash);
        })
        .children(row_content(colors, tokens));
    Some(button.into_any_element())
}
