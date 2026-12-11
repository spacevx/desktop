use desktop_kit::{
    Theme, TooltipDirection, TooltipExt,
    icons::{icon, octicons},
    tokens::{Tokens, coauthors as layout},
};
use desktop_state::{Author, Removability, UserHit};
use gpui_kit::{
    AnyElement, BoxShadow, ClickEvent, Context, Div, FontWeight, InteractiveElement, IntoElement,
    MouseButton, ParentElement, Pixels, Render, Rgba, Role, SharedString, Stateful,
    StatefulInteractiveElement, Styled, Window, anchored,
    base::{InputBase, input::Input},
    deferred, div, point,
    prelude::FluentBuilder,
    px,
};

use super::{AuthorInputView, Completions, Editability, PLACEHOLDER};

const LABEL: &str = "Co-Authors\u{a0}";
const GROUP_LABEL: &str = "Co-Authors";
const UNKNOWN_HINT: &str = "Search for user";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FocusState {
    Focused,
    Unfocused,
}

const fn removability(editability: Editability) -> Removability {
    match editability {
        Editability::Editable => Removability::Removable,
        Editability::ReadOnly => Removability::Fixed,
    }
}

fn focus_shadow(tokens: &Tokens) -> BoxShadow {
    BoxShadow {
        color: tokens.text_field_focus_shadow_color.into(),
        offset: point(px(0.0), px(0.0)),
        blur_radius: px(0.0),
        spread_radius: px(1.0),
        inset: false,
    }
}

fn measured_width(text: &str, window: &Window) -> Pixels {
    let style = window.text_style();
    let font_size = style.font_size.to_pixels(window.rem_size());
    window
        .text_system()
        .shape_line(
            SharedString::from(text.to_owned()),
            font_size,
            &[style.to_run(text.len())],
            None,
        )
        .width
}

fn chip_colors(author: &Author, focus: FocusState, tokens: &Tokens) -> (Rgba, Rgba, Rgba) {
    match (focus, author) {
        (FocusState::Focused, Author::Known(_) | Author::Unknown(_)) => (
            tokens.box_selected_active_background_color,
            tokens.box_selected_active_text_color,
            tokens.box_selected_active_text_color,
        ),
        (FocusState::Unfocused, Author::Known(_)) => (
            tokens.co_author_tag_background_color,
            tokens.co_author_tag_border_color,
            tokens.text_color,
        ),
        (FocusState::Unfocused, Author::Unknown(_)) => (
            tokens.form_error_background,
            tokens.form_error_border_color,
            tokens.form_error_text_color,
        ),
    }
}

fn chip_frame(author: &Author, focus: FocusState, tokens: &Tokens) -> Div {
    let (background, border, text) = chip_colors(author, focus, tokens);
    div()
        .flex()
        .flex_row()
        .items_center()
        .rounded(tokens.border_radius)
        .border(layout::CHIP_BORDER_WIDTH)
        .border_color(border)
        .bg(background)
        .text_color(text)
        .px(layout::CHIP_PADDING_X)
        .py(layout::CHIP_PADDING_Y)
        .mx(layout::CHIP_MARGIN_X)
}

fn completion_content(hit: &UserHit, secondary: Rgba, tokens: &Tokens) -> Div {
    let username = div()
        .flex_none()
        .mr(tokens.spacing_half)
        .font_weight(FontWeight(f32::from(tokens.font_weight_semibold)))
        .text_ellipsis();
    match hit {
        UserHit::Known(known) => {
            let handle = known
                .username
                .clone()
                .unwrap_or_else(|| known.email.clone());
            div()
                .flex()
                .flex_row()
                .min_w_0()
                .child(username.child(handle))
                .child(
                    div()
                        .min_w_0()
                        .text_ellipsis()
                        .text_color(secondary)
                        .child(known.name.clone()),
                )
        }
        UserHit::Unknown { username: login } => div()
            .flex()
            .flex_row()
            .items_center()
            .italic()
            .child(username.child(login.clone()))
            .child(
                div()
                    .text_size(tokens.font_size_sm)
                    .text_color(secondary)
                    .child(UNKNOWN_HINT),
            ),
    }
}

fn container_frame(focus: FocusState, editability: Editability, tokens: &Tokens) -> Stateful<Div> {
    let background = match editability {
        Editability::Editable => tokens.box_background_color,
        Editability::ReadOnly => tokens.box_alt_background_color,
    };
    div()
        .id("co-author-input-container")
        .role(Role::Group)
        .aria_label(GROUP_LABEL)
        .flex()
        .flex_none()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap_y(layout::CHIP_ROW_GAP)
        .px(tokens.spacing_half)
        .bg(background)
        .border_x(tokens.contrast_border.width)
        .border_b(tokens.contrast_border.width)
        .border_color(tokens.contrast_border.color)
        .rounded_b(tokens.border_radius)
        .when(focus == FocusState::Focused, |container| {
            container
                .border_t(tokens.contrast_border.width)
                .mt(-tokens.contrast_border.width)
                .border_color(tokens.focus_color)
                .shadow(vec![focus_shadow(tokens)])
        })
}

impl AuthorInputView {
    fn chip(&self, index: usize, author: &Author, cx: &Context<'_, Self>) -> AnyElement {
        let tokens = Theme::tokens(cx);
        let focus = if self.focused_author == Some(index) {
            FocusState::Focused
        } else {
            FocusState::Unfocused
        };
        let display = author.display_text();
        let (_, _, text) = chip_colors(author, focus, tokens);
        let state_icon = (!author.is_known()).then(|| {
            icon(octicons::STOP, layout::CHIP_STATE_ICON_HEIGHT)
                .text_color(text)
                .mx(layout::CHIP_STATE_ICON_MARGIN_X)
                .pb(layout::CHIP_ERROR_ICON_PADDING_BOTTOM)
        });
        let remove = div()
            .id(("co-author-remove", index))
            .role(Role::Button)
            .aria_label(format!("Remove {display}"))
            .child(
                icon(octicons::X, layout::CHIP_REMOVE_ICON_HEIGHT)
                    .text_color(text)
                    .mx(layout::CHIP_REMOVE_ICON_MARGIN_X)
                    .mb(layout::CHIP_REMOVE_ICON_MARGIN_BOTTOM),
            )
            .when(self.editability == Editability::Editable, |button| {
                button.on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    this.remove(index, desktop_state::RemovalDirection::Forward, window, cx);
                }))
            });
        let chip = chip_frame(author, focus, tokens)
            .id(("co-author", index))
            .role(Role::ListBoxOption)
            .aria_label(author.accessible_label(removability(self.editability)))
            .aria_selected(focus == FocusState::Focused)
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.focus_author(Some(index), window, cx);
            }))
            .child(display)
            .children(state_icon)
            .child(remove);
        match author.tooltip() {
            Some(tooltip) => chip
                .with_tooltip(tooltip, TooltipDirection::North)
                .into_any_element(),
            None => chip.into_any_element(),
        }
    }

    fn completion_row(
        row: usize,
        hit: &UserHit,
        completions: &Completions,
        cx: &Context<'_, Self>,
    ) -> Stateful<Div> {
        let tokens = Theme::tokens(cx);
        let is_selected = completions.selected == Some(row);
        let (background, text, secondary) = if is_selected {
            (
                tokens.box_selected_active_background_color,
                tokens.box_selected_active_text_color,
                tokens.box_selected_active_text_color,
            )
        } else {
            (
                tokens.background_color,
                tokens.text_color,
                tokens.text_secondary_color,
            )
        };
        div()
            .id(("co-author-completion", row))
            .role(Role::ListBoxOption)
            .aria_label(hit.completion_text())
            .aria_selected(is_selected)
            .flex()
            .items_center()
            .flex_none()
            .h(layout::COMPLETION_ROW_HEIGHT)
            .px(tokens.spacing)
            .when(row > 0, |item| {
                item.border_t(tokens.base_border.width)
                    .border_color(tokens.base_border.color)
            })
            .bg(background)
            .text_color(text)
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.insert_at(row, window, cx);
            }))
            .child(completion_content(hit, secondary, tokens))
    }

    fn completion_popup(&self, cx: &Context<'_, Self>) -> Option<AnyElement> {
        let completions = self
            .completions
            .as_ref()
            .filter(|open| !open.hits.is_empty())?;
        let tokens = Theme::tokens(cx);
        let rows: Vec<Stateful<Div>> = completions
            .hits
            .iter()
            .enumerate()
            .map(|(row, hit)| Self::completion_row(row, hit, completions, cx))
            .collect();
        let shadow = BoxShadow {
            color: layout::COMPLETION_SHADOW_COLOR.into(),
            offset: point(px(0.0), px(0.0)),
            blur_radius: layout::COMPLETION_SHADOW_BLUR,
            spread_radius: px(0.0),
            inset: false,
        };
        let list = div()
            .id("co-author-completions")
            .role(Role::ListBox)
            .aria_label(GROUP_LABEL)
            .occlude()
            .flex()
            .flex_col()
            .w(layout::USER_COMPLETION_WIDTH)
            .max_h(layout::COMPLETION_MAXIMUM_HEIGHT)
            .overflow_y_scroll()
            .rounded(tokens.border_radius)
            .bg(tokens.background_color)
            .shadow(vec![shadow])
            .children(rows);
        Some(
            div()
                .absolute()
                .top_full()
                .left_0()
                .child(
                    deferred(anchored().snap_to_window().child(list))
                        .with_priority(layout::COMPLETION_PRIORITY),
                )
                .into_any_element(),
        )
    }

    fn text_entry(&self, window: &Window, cx: &mut Context<'_, Self>) -> impl IntoElement + use<> {
        let value = self.value(cx);
        let sample = if value.is_empty() {
            PLACEHOLDER
        } else {
            value.as_str()
        };
        let width = measured_width(sample, window) + Theme::tokens(cx).spacing;
        let popup = self.completion_popup(cx);
        let is_focused = self
            .input
            .read(cx)
            .presentation()
            .focus_handle()
            .is_focused(window);
        div()
            .relative()
            .flex()
            .flex_1()
            .min_w(width)
            .capture_key_down(cx.listener(Self::on_input_key))
            .child(
                InputBase::new("co-author-input")
                    .accessibility_label(GROUP_LABEL)
                    .focused(is_focused)
                    .disabled(self.editability == Editability::ReadOnly)
                    .flex()
                    .flex_1()
                    .items_center()
                    .h(Theme::tokens(cx).text_field_height)
                    .child(Input::new(&self.input)),
            )
            .children(popup)
    }
}

impl Render for AuthorInputView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let tokens = Theme::tokens(cx);
        let is_focused = self.chips_focus.is_focused(window)
            || self
                .input
                .read(cx)
                .presentation()
                .focus_handle()
                .is_focused(window);
        let chips: Vec<AnyElement> = self
            .authors
            .iter()
            .enumerate()
            .map(|(index, author)| self.chip(index, author, cx))
            .collect();
        let text_entry = self.text_entry(window, cx);
        let focus = if is_focused {
            FocusState::Focused
        } else {
            FocusState::Unfocused
        };
        container_frame(focus, self.editability, tokens)
            .track_focus(&self.chips_focus)
            .on_key_down(cx.listener(Self::on_chip_key))
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                if this.focused_author.is_none() {
                    this.focus(window, cx);
                }
            }))
            .when_some(self.last_action.clone(), |container, action| {
                container.aria_description(action)
            })
            .child(
                div()
                    .flex_none()
                    .text_color(tokens.text_secondary_color)
                    .child(LABEL),
            )
            .children(chips)
            .child(text_entry)
    }
}
