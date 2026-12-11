use desktop_kit::{
    Button, Checkbox, CheckboxValue, Popover, PopoverPlacement, Theme, TooltipDirection,
    TooltipExt,
    icons::{IconSymbol, icon, octicons},
    style::{KitStyled, RingOffset},
    tokens::{Tokens, changes_filter as layout, form, layout as kit_layout},
};
use desktop_state::{FileFilterOption, option_count};
use gpui_kit::{
    AnyElement, App, Context, Edges, FontWeight, InteractiveElement, IntoElement, ParentElement,
    Pixels, Rgba, Styled, Svg, WeakEntity, Window, base, div, prelude::FluentBuilder,
};

use super::{ChangesFilterView, OptionsPopover};

const TITLE: &str = "Filter Options";
const CLOSE_LABEL: &str = "Close";
const CLEAR_LABEL: &str = "Clear filters";
const TRIGGER_GROUP: &str = "changes-filter-options";
const CLOSE_GROUP: &str = "changes-filter-options-close";

struct OptionRow {
    option: FileFilterOption,
    label: String,
    value: CheckboxValue,
}

fn options_label(active: usize) -> String {
    if active == 0 {
        TITLE.to_owned()
    } else {
        format!("{TITLE} ({active} applied)")
    }
}

fn badge(tokens: &Tokens) -> impl IntoElement + use<> {
    div()
        .absolute()
        .right(layout::BADGE_RIGHT)
        .top(layout::BADGE_TOP)
        .p(layout::BADGE_RING_WIDTH)
        .rounded_full()
        .bg(tokens.secondary_button_background)
        .child(
            div()
                .size(layout::BADGE_SIZE)
                .rounded_full()
                .bg(tokens.box_selected_active_background_color),
        )
}

fn glyph(symbol: IconSymbol, color: Rgba, hover: Option<Rgba>) -> Svg {
    icon(symbol, layout::BUTTON_ICON_HEIGHT)
        .text_color(color)
        .when_some(hover, |glyph, hover| {
            glyph.group_hover(TRIGGER_GROUP, move |style| style.text_color(hover))
        })
}

fn trigger(active: usize, tokens: &Tokens) -> AnyElement {
    let label = options_label(active);
    let (filter_color, hover_filter) = if active == 0 {
        (tokens.text_color, Some(tokens.text_secondary_color))
    } else {
        (tokens.box_selected_active_background_color, None)
    };
    let hover_border = tokens.secondary_button_hover_border_color;
    let hover_text = tokens.text_secondary_color;
    let hover_background = tokens.box_alt_background_color;
    base::Button::new("changes-filter-options")
        .group(TRIGGER_GROUP)
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .justify_between()
        .gap(tokens.spacing_half)
        .h(tokens.button_height)
        .pl(tokens.spacing)
        .pr(tokens.spacing_half)
        .border_1()
        .border_r(Pixels::ZERO)
        .border_color(tokens.secondary_button_border_color)
        .rounded_l(tokens.button_border_radius)
        .bg(tokens.secondary_button_background)
        .text_color(tokens.text_color)
        .font_weight(FontWeight(f32::from(tokens.font_weight_semibold)))
        .hover(move |style| style.bg(hover_background).border_color(hover_border))
        .focus_visible(|style| {
            style.focus_ring(
                tokens,
                RingOffset::Outside(form::BUTTON_FOCUS_RING_OFFSET),
                tokens.background_color,
            )
        })
        .accessibility_label(label.clone())
        .with_tooltip(label, TooltipDirection::South)
        .child(glyph(octicons::FILTER, filter_color, hover_filter))
        .when(active > 0, |button| button.child(badge(tokens)))
        .child(glyph(
            octicons::TRIANGLE_DOWN,
            tokens.text_color,
            Some(hover_text),
        ))
        .into_any_element()
}

fn close_button(view: WeakEntity<ChangesFilterView>, tokens: &Tokens) -> impl IntoElement + use<> {
    let hover_color = tokens.text_color;
    let secondary_color = tokens.text_secondary_color;
    base::Button::new("changes-filter-options-close")
        .group(CLOSE_GROUP)
        .flex()
        .items_center()
        .justify_center()
        .size(kit_layout::CLOSE_BUTTON_SIZE)
        .cursor_pointer()
        .focus_visible(|style| {
            style.focus_ring(
                tokens,
                RingOffset::Outside(Pixels::ZERO),
                tokens.background_color,
            )
        })
        .accessibility_label(CLOSE_LABEL)
        .on_click(move |_event, _window, cx| {
            view.update(cx, |this, cx| this.set_options(OptionsPopover::Closed, cx))
                .ok();
        })
        .child(
            icon(octicons::X, kit_layout::CLOSE_ICON_HEIGHT)
                .text_color(secondary_color)
                .group_hover(CLOSE_GROUP, move |style| style.text_color(hover_color)),
        )
}

fn header(view: WeakEntity<ChangesFilterView>, tokens: &Tokens) -> impl IntoElement + use<> {
    div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .child(
            div()
                .text_size(tokens.font_size * layout::POPOVER_TITLE_SCALE)
                .font_weight(FontWeight::BOLD)
                .child(TITLE),
        )
        .child(close_button(view, tokens))
}

fn checkboxes(
    rows: Vec<OptionRow>,
    view: &WeakEntity<ChangesFilterView>,
) -> impl Iterator<Item = Checkbox> + use<> {
    let view = view.clone();
    rows.into_iter().enumerate().map(move |(index, row)| {
        let toggled = view.clone();
        Checkbox::new(("changes-filter-option", index), row.label)
            .value(row.value)
            .on_change(move |_value, _window, cx| {
                toggled
                    .update(cx, |this, cx| this.toggle_option(row.option, cx))
                    .ok();
            })
    })
}

fn footer(view: WeakEntity<ChangesFilterView>, tokens: &Tokens) -> impl IntoElement + use<> {
    let clear =
        Button::new("changes-filter-clear", CLEAR_LABEL).on_click(move |_event, _window, cx| {
            view.update(cx, ChangesFilterView::clear_filters).ok();
        });
    div()
        .flex()
        .pt(tokens.spacing_half)
        .pb(tokens.spacing)
        .child(clear)
}

impl ChangesFilterView {
    fn set_options(&mut self, options: OptionsPopover, cx: &mut Context<'_, Self>) {
        if self.options != options {
            self.options = options;
            cx.notify();
        }
    }

    fn toggle_option(&mut self, option: FileFilterOption, cx: &mut Context<'_, Self>) {
        self.set_options(OptionsPopover::Closed, cx);
        self.repository.update(cx, |repository, cx| {
            repository.toggle_changes_filter_option(option, cx);
        });
    }

    fn clear_filters(&mut self, cx: &mut Context<'_, Self>) {
        self.set_options(OptionsPopover::Closed, cx);
        self.repository
            .update(cx, desktop_state::RepositoryState::clear_changes_filters);
    }

    fn option_rows(&self, cx: &App) -> Vec<OptionRow> {
        let state = self.repository.read(cx);
        let files = state.changes().working_directory().files();
        let filter = state.file_list_filter();
        FileFilterOption::ALL
            .into_iter()
            .map(|option| OptionRow {
                option,
                label: format!(
                    "{} ({})",
                    option.label(),
                    option_count(files, &self.rows, option)
                ),
                value: if filter.is_enabled(option) {
                    CheckboxValue::On
                } else {
                    CheckboxValue::Off
                },
            })
            .collect()
    }

    fn options_content(
        &self,
        cx: &Context<'_, Self>,
    ) -> impl FnOnce(&mut Window, &mut App) -> AnyElement + 'static {
        let rows = self.option_rows(cx);
        let has_filters = self
            .repository
            .read(cx)
            .file_list_filter()
            .has_active_filters();
        let view = cx.weak_entity();
        move |_window, cx| {
            let tokens = Theme::tokens(cx);
            div()
                .min_w(layout::POPOVER_MINIMUM_WIDTH)
                .child(header(view.clone(), tokens))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .my(tokens.spacing)
                        .children(checkboxes(rows, &view)),
                )
                .when(has_filters, |content| content.child(footer(view, tokens)))
                .into_any_element()
        }
    }
    pub(super) fn options_button(&self, cx: &mut Context<'_, Self>) -> impl IntoElement + use<> {
        let tokens = Theme::tokens(cx);
        let active = self
            .repository
            .read(cx)
            .file_list_filter()
            .active_option_count();
        let padding = Edges {
            top: tokens.spacing,
            right: tokens.spacing,
            bottom: Pixels::ZERO,
            left: tokens.spacing,
        };
        let view = cx.weak_entity();
        Popover::new("changes-filter-options-popover")
            .placement(PopoverPlacement::BelowEnd)
            .offset(layout::POPOVER_OFFSET)
            .content_padding(padding)
            .open(self.options == OptionsPopover::Open)
            .on_open_change(move |is_open, _window, cx| {
                let options = if is_open {
                    OptionsPopover::Open
                } else {
                    OptionsPopover::Closed
                };
                view.update(cx, |this, cx| this.set_options(options, cx))
                    .ok();
            })
            .trigger(move |_is_open, _window, cx| trigger(active, Theme::tokens(cx)))
            .content(self.options_content(cx))
    }
}
