use desktop_kit::{
    Checkbox, CheckboxValue, Popover, PopoverPlacement, RadioButton, RadioGroup, RadioSelection,
    Theme, TooltipDirection, TooltipExt,
    icons::{icon, octicons},
    tokens::{Tokens, diff as metrics},
};
use desktop_state::{DiffLayout, DiffOptions, WhitespaceVisibility};
use gpui_kit::{
    AnyElement, App, Context, Div, FontWeight, InteractiveElement, IntoElement, ParentElement,
    Role, StatefulInteractiveElement, Styled, WeakEntity, Window, div,
};

use super::{ChangesPane, interaction::OptionsPopover, whitespace_hint::popover_title};

const OPTIONS_LABEL: &str = "Diff Options";
const WHITESPACE_LEGEND: &str = "Whitespace";
const HIDE_WHITESPACE_LABEL: &str = "Hide whitespace changes";
const WHITESPACE_NOTE: &str =
    "Interacting with individual lines or hunks will be disabled while hiding whitespace.";
const DISPLAY_LEGEND: &str = "Diff display";
const UNIFIED_LABEL: &str = "Unified";
const SPLIT_LABEL: &str = "Split";

const fn radio(is_selected: bool) -> RadioSelection {
    if is_selected {
        RadioSelection::Selected
    } else {
        RadioSelection::Unselected
    }
}

fn legend(text: &'static str, tokens: &Tokens) -> Div {
    div()
        .mb(metrics::OPTIONS_SECTION_SPACING)
        .font_weight(FontWeight::BOLD)
        .child(text)
        .text_color(tokens.text_color)
}

fn whitespace_section(
    pane: &WeakEntity<ChangesPane>,
    options: DiffOptions,
    tokens: &Tokens,
) -> Div {
    let pane = pane.clone();
    let value = match options.whitespace {
        WhitespaceVisibility::Shown => CheckboxValue::Off,
        WhitespaceVisibility::Hidden => CheckboxValue::On,
    };
    div()
        .my(metrics::OPTIONS_SECTION_SPACING)
        .child(legend(WHITESPACE_LEGEND, tokens))
        .child(
            Checkbox::new("diff-options-hide-whitespace", HIDE_WHITESPACE_LABEL)
                .value(value)
                .on_change(move |value, _window, cx| {
                    let whitespace = match value {
                        CheckboxValue::On | CheckboxValue::Mixed => WhitespaceVisibility::Hidden,
                        CheckboxValue::Off => WhitespaceVisibility::Shown,
                    };
                    pane.update(cx, |pane, cx| pane.set_whitespace(whitespace, cx))
                        .ok();
                }),
        )
        .child(
            div()
                .my(metrics::OPTIONS_SECTION_SPACING)
                .text_color(tokens.text_secondary_color)
                .child(WHITESPACE_NOTE),
        )
}

fn layout_button(
    pane: &WeakEntity<ChangesPane>,
    layout: DiffLayout,
    options: DiffOptions,
) -> RadioButton {
    let (id, label) = match layout {
        DiffLayout::Unified => ("diff-options-unified", UNIFIED_LABEL),
        DiffLayout::SideBySide => ("diff-options-split", SPLIT_LABEL),
    };
    let pane = pane.clone();
    RadioButton::new(id, label)
        .selection(radio(options.layout == layout))
        .on_select(move |_window, cx| {
            pane.update(cx, |_, cx| ChangesPane::set_layout(layout, cx))
                .ok();
        })
}

fn display_section(pane: &WeakEntity<ChangesPane>, options: DiffOptions, tokens: &Tokens) -> Div {
    div()
        .mt(metrics::OPTIONS_SECTION_SPACING)
        .child(legend(DISPLAY_LEGEND, tokens))
        .child(
            RadioGroup::new("diff-options-display")
                .button(layout_button(pane, DiffLayout::Unified, options))
                .button(layout_button(pane, DiffLayout::SideBySide, options)),
        )
}

fn content(pane: &WeakEntity<ChangesPane>, options: DiffOptions, cx: &App) -> Div {
    let tokens = Theme::tokens(cx);
    div()
        .w(metrics::OPTIONS_POPOVER_WIDTH)
        .child(popover_title(OPTIONS_LABEL, tokens))
        .child(whitespace_section(pane, options, tokens))
        .child(display_section(pane, options, tokens))
}

fn trigger(is_open: bool, tokens: &Tokens) -> AnyElement {
    let hover_color = tokens.text_secondary_color;
    div()
        .id("diff-options-button")
        .role(Role::Button)
        .aria_label(OPTIONS_LABEL)
        .aria_expanded(is_open)
        .flex()
        .flex_row()
        .items_center()
        .text_color(tokens.text_color)
        .child(
            icon(octicons::GEAR, metrics::OPTIONS_ICON_HEIGHT)
                .text_color(tokens.text_color)
                .group_hover("diff-options-button", move |style| {
                    style.text_color(hover_color)
                }),
        )
        .child(
            icon(octicons::TRIANGLE_DOWN, metrics::OPTIONS_ICON_HEIGHT)
                .text_color(tokens.text_color)
                .group_hover("diff-options-button", move |style| {
                    style.text_color(hover_color)
                }),
        )
        .group("diff-options-button")
        .with_tooltip(OPTIONS_LABEL, TooltipDirection::North)
        .into_any_element()
}

impl ChangesPane {
    pub(super) fn options_button(&self, _window: &Window, cx: &Context<'_, Self>) -> AnyElement {
        let tokens = Theme::tokens(cx);
        let pane = cx.weak_entity();
        let content_pane = pane.clone();
        let options = self.interaction.options;
        let is_open = self.interaction.popover == OptionsPopover::Open;
        div()
            .flex_none()
            .mr(tokens.spacing_half)
            .child(
                Popover::new("diff-options")
                    .placement(PopoverPlacement::BelowEnd)
                    .open(is_open)
                    .on_open_change(move |is_open, _window, cx| {
                        let popover = if is_open {
                            OptionsPopover::Open
                        } else {
                            OptionsPopover::Closed
                        };
                        pane.update(cx, |pane, cx| pane.set_options_popover(popover, cx))
                            .ok();
                    })
                    .trigger(move |is_open, _window, cx| trigger(is_open, Theme::tokens(cx)))
                    .content(move |_window, cx| content(&content_pane, options, cx)),
            )
            .into_any_element()
    }
}
