use std::rc::Rc;

use desktop_kit::{
    Theme, TooltipDirection, TooltipExt,
    icons::{custom, icon, octicons},
    tokens::{Tokens, changes as layout, coauthors as metrics, form},
};
use gpui_kit::{
    AnyElement, App, ClickEvent, Div, InteractiveElement, IntoElement, ParentElement, Role,
    Stateful, StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder,
};

use super::menus::{CoAuthorToggle, toggle_label};

const OPTIONS_LABEL: &str = "Configure commit options";
const TOGGLE_GROUP: &str = "co-authors-toggle";
const OPTIONS_GROUP: &str = "commit-options-button";

pub(crate) type ActionHandler = Rc<dyn Fn(&mut Window, &mut App)>;

pub(crate) struct ActionButtons {
    pub(crate) id: &'static str,
    pub(crate) toggle: Option<CoAuthorToggle>,
    pub(crate) is_busy: bool,
    pub(crate) on_toggle: ActionHandler,
    pub(crate) on_options: ActionHandler,
}

fn options_button(id: String, is_busy: bool, tokens: &Tokens) -> Stateful<Div> {
    let hover = tokens.text_color;
    div()
        .id(id)
        .group(OPTIONS_GROUP)
        .role(Role::Button)
        .aria_label(OPTIONS_LABEL)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .w(layout::ACTION_BUTTON_WIDTH)
        .h(layout::ACTION_BUTTON_HEIGHT)
        .when(is_busy, |button| button.opacity(form::DISABLED_OPACITY))
        .child(
            icon(octicons::GEAR, layout::ACTION_ICON_HEIGHT)
                .text_color(tokens.text_secondary_color)
                .when(!is_busy, |glyph| {
                    glyph.group_hover(OPTIONS_GROUP, move |style| style.text_color(hover))
                }),
        )
}

fn toggle_button(buttons: &ActionButtons, toggle: CoAuthorToggle, tokens: &Tokens) -> AnyElement {
    let label = toggle_label(toggle);
    let (color, hover) = if toggle.is_shown {
        (tokens.link_button_color, tokens.link_button_hover_color)
    } else {
        (tokens.text_secondary_color, tokens.text_color)
    };
    let is_busy = buttons.is_busy;
    let on_toggle = Rc::clone(&buttons.on_toggle);
    div()
        .id(format!("{}-co-authors-toggle", buttons.id))
        .group(TOGGLE_GROUP)
        .role(Role::Button)
        .aria_label(label)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .w(layout::ACTION_BUTTON_WIDTH)
        .h(layout::ACTION_BUTTON_HEIGHT)
        .when(is_busy, |button| button.opacity(form::DISABLED_OPACITY))
        .when(!is_busy, |button| {
            button.on_click(move |_: &ClickEvent, window, cx| {
                cx.stop_propagation();
                on_toggle(window, cx);
            })
        })
        .child(
            icon(custom::ADD_AUTHOR, metrics::ADD_AUTHOR_ICON_HEIGHT)
                .text_color(color)
                .when(!is_busy, |glyph| {
                    glyph.group_hover(TOGGLE_GROUP, move |style| style.text_color(hover))
                }),
        )
        .with_tooltip(label, TooltipDirection::North)
        .into_any_element()
}

fn separator(tokens: &Tokens) -> impl IntoElement + use<> {
    div()
        .flex_none()
        .w(metrics::ACTION_SEPARATOR_WIDTH)
        .mx(tokens.spacing_half)
        .my(metrics::ACTION_SEPARATOR_INSET)
        .bg(tokens.commit_message_action_button_separator_color)
}

pub(crate) fn action_buttons(buttons: &ActionButtons, cx: &App) -> Vec<AnyElement> {
    let tokens = Theme::tokens(cx);
    let on_options = Rc::clone(&buttons.on_options);
    let is_busy = buttons.is_busy;
    let options = options_button(format!("{}-options", buttons.id), is_busy, tokens)
        .aria_expanded(false)
        .when(!is_busy, |button| {
            button.on_click(move |_: &ClickEvent, window, cx| {
                cx.stop_propagation();
                on_options(window, cx);
            })
        })
        .with_tooltip(OPTIONS_LABEL, TooltipDirection::North)
        .into_any_element();
    match buttons.toggle {
        Some(toggle) => vec![
            toggle_button(buttons, toggle, tokens),
            separator(tokens).into_any_element(),
            options,
        ],
        None => vec![options],
    }
}
