use desktop_kit::{
    Theme,
    style::{KitStyled, RingOffset},
    tokens::{Tokens, app_menu, window as chrome},
};
use gpui_kit::{
    AnyElement, App, Context, Div, HighlightStyle, HoverListenerMode, InteractiveElement,
    IntoElement, MouseButton, ParentElement, Pixels, Render, Rgba, Role, SharedString, Stateful,
    StatefulInteractiveElement, Styled, StyledText, UnderlineStyle, Window, anchored, deferred,
    div, point, prelude::FluentBuilder,
};

use super::{
    AppMenuBar,
    model::{AccessText, Menu, MenuEntry, MenuItem},
};

const BAR_LABEL: &str = "Application menu";
const FULL_OPACITY: f32 = 1.0;
const PANE_PRIORITY_STEP: usize = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AccessKeyHighlight {
    Shown,
    Hidden,
}

impl AccessKeyHighlight {
    const fn when(is_shown: bool) -> Self {
        if is_shown { Self::Shown } else { Self::Hidden }
    }
}

fn access_label(label: &AccessText, highlight: AccessKeyHighlight) -> StyledText {
    let text = StyledText::new(label.text.clone());
    let underline = HighlightStyle {
        underline: Some(UnderlineStyle {
            thickness: app_menu::ACCESS_KEY_UNDERLINE_THICKNESS,
            color: None,
            wavy: false,
        }),
        ..HighlightStyle::default()
    };
    match (&label.access_key, highlight) {
        (Some(access_key), AccessKeyHighlight::Shown) => {
            text.with_highlights([(access_key.range.clone(), underline)])
        }
        (Some(_), AccessKeyHighlight::Hidden)
        | (None, AccessKeyHighlight::Shown | AccessKeyHighlight::Hidden) => text,
    }
}

fn separator(tokens: &Tokens) -> Div {
    div()
        .flex_none()
        .h(app_menu::DIVIDER_THICKNESS)
        .my(app_menu::DIVIDER_MARGIN)
        .bg(tokens.app_menu_divider_color)
}

fn accelerator_label(text: SharedString, color: Rgba, tokens: &Tokens) -> Div {
    div()
        .flex_none()
        .mr(tokens.spacing)
        .text_color(color)
        .child(text)
}

impl AppMenuBar {
    fn button_frame(&self, index: usize, menu: &Menu, cx: &App) -> Stateful<Div> {
        let tokens = Theme::tokens(cx);
        let is_open = self.navigation.open_menu() == Some(index);
        let is_focused = self.navigation.focused_button() == Some(index);
        let hover_background = tokens.app_menu_button_hover_background_color;
        let hover_color = tokens.app_menu_button_hover_color;
        div()
            .id(("app-menu-button", index))
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .h_full()
            .px(tokens.spacing)
            .text_color(tokens.app_menu_button_color)
            .role(Role::MenuItem)
            .aria_label(menu.label.text.clone())
            .aria_expanded(is_open)
            .when(!is_open && !self.has_popup(cx), |button| {
                button.hover(|style| style.bg(hover_background).text_color(hover_color))
            })
            .when(is_focused, |button| {
                button
                    .bg(hover_background)
                    .text_color(hover_color)
                    .focus_ring(
                        tokens,
                        RingOffset::Inside(app_menu::BUTTON_FOCUS_RING_GAP),
                        hover_background,
                    )
            })
            .when(is_open, |button| {
                button
                    .bg(tokens.app_menu_button_active_background_color)
                    .text_color(tokens.app_menu_button_active_color)
            })
    }

    fn button(
        &self,
        index: usize,
        menu: &Menu,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) -> Stateful<Div> {
        let is_open = self.navigation.open_menu() == Some(index);
        let highlight =
            AccessKeyHighlight::when(self.navigation.highlights_button_access_key(index));
        let label_opacity = if is_open || window.is_window_active() {
            FULL_OPACITY
        } else {
            chrome::INACTIVE_OPACITY
        };
        self.button_frame(index, menu, cx)
            .hover_listener_mode(HoverListenerMode::InputModalityIndependent)
            .on_hover(cx.listener(move |this, is_hovered: &bool, window, cx| {
                if *is_hovered {
                    this.button_hovered(index, window, cx);
                }
            }))
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
            .on_click(cx.listener(move |this, _, window, cx| {
                this.button_clicked(index, window, cx);
            }))
            .child(
                div()
                    .opacity(label_opacity)
                    .child(access_label(&menu.label, highlight)),
            )
            .when(is_open, |button| {
                button.child(self.pane_anchor(menu, window, cx))
            })
    }

    fn pane_anchor(&self, menu: &Menu, window: &Window, cx: &mut Context<'_, Self>) -> Div {
        let priority = usize::from(Theme::tokens(cx).foldout_z_index) + PANE_PRIORITY_STEP;
        div().absolute().top_full().left_0().child(
            deferred(
                anchored()
                    .snap_to_window()
                    .child(self.pane(menu, window, cx)),
            )
            .with_priority(priority),
        )
    }

    fn pane(&self, menu: &Menu, window: &Window, cx: &mut Context<'_, Self>) -> Stateful<Div> {
        let tokens = Theme::tokens(cx);
        let available_height = window.viewport_size().height - tokens.win32_title_bar_height;
        let entries: Vec<AnyElement> = menu
            .entries
            .iter()
            .enumerate()
            .map(|(index, entry)| match entry {
                MenuEntry::Separator => separator(tokens).into_any_element(),
                MenuEntry::Item(item) => self.item(index, item, cx).into_any_element(),
            })
            .collect();
        div()
            .id("app-menu-pane")
            .occlude()
            .flex()
            .flex_col()
            .max_h(available_height * app_menu::PANE_MAXIMUM_HEIGHT_RATIO)
            .overflow_y_scroll()
            .pb(tokens.spacing_half)
            .bg(tokens.app_menu_pane_background_color)
            .text_color(tokens.app_menu_pane_color)
            .role(Role::Menu)
            .aria_label(menu.label.text.clone())
            .children(entries)
    }

    fn item(&self, index: usize, item: &MenuItem, cx: &mut Context<'_, Self>) -> Stateful<Div> {
        let tokens = Theme::tokens(cx);
        let is_selected = self.navigation.selected_item() == Some(index);
        let highlight = AccessKeyHighlight::when(self.navigation.is_access_key_navigation());
        let accelerator_color = if is_selected {
            tokens.box_selected_active_text_color
        } else {
            tokens.app_menu_pane_secondary_color
        };
        let accelerator = item
            .accelerator
            .clone()
            .map(|text| accelerator_label(text, accelerator_color, tokens));
        div()
            .id(("app-menu-item", index))
            .flex()
            .flex_row()
            .flex_none()
            .items_center()
            .h(app_menu::ITEM_HEIGHT)
            .role(Role::MenuItem)
            .aria_label(item.label.text.clone())
            .when_some(
                item.accelerator.clone(),
                StatefulInteractiveElement::aria_keyshortcuts,
            )
            .when(is_selected, |row| {
                row.bg(tokens.box_selected_active_background_color)
                    .text_color(tokens.box_selected_active_text_color)
                    .aria_active_descendant()
            })
            .when(!item.is_enabled, |row| {
                row.opacity(app_menu::DISABLED_ITEM_OPACITY)
            })
            .hover_listener_mode(HoverListenerMode::InputModalityIndependent)
            .on_hover(cx.listener(move |this, is_hovered: &bool, _, cx| {
                this.item_hover_changed(index, *is_hovered, cx);
            }))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.item_clicked(index, window, cx);
            }))
            .child(
                div()
                    .flex_1()
                    .ml(tokens.spacing_double)
                    .mr(tokens.spacing)
                    .whitespace_nowrap()
                    .child(access_label(&item.label, highlight)),
            )
            .children(accelerator)
    }

    fn overlay(&self, window: &Window, cx: &mut Context<'_, Self>) -> Option<AnyElement> {
        self.navigation.open_menu()?;
        let tokens = Theme::tokens(cx);
        let top = tokens.win32_title_bar_height - app_menu::TITLE_BAR_BORDER_WIDTH;
        let viewport = window.viewport_size();
        let overlay = div()
            .w(viewport.width)
            .h(viewport.height - top)
            .bg(tokens.overlay_background_color)
            .occlude()
            .on_mouse_down(MouseButton::Left, cx.listener(Self::overlay_pressed));
        Some(
            deferred(anchored().position(point(Pixels::ZERO, top)).child(overlay))
                .with_priority(usize::from(tokens.foldout_z_index))
                .into_any_element(),
        )
    }
}

impl Render for AppMenuBar {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let buttons: Vec<Stateful<Div>> = self
            .menus
            .iter()
            .enumerate()
            .map(|(index, menu)| self.button(index, menu, window, cx))
            .collect();
        div()
            .id("app-menu-bar")
            .flex()
            .flex_row()
            .flex_none()
            .h_full()
            .role(Role::MenuBar)
            .aria_label(BAR_LABEL)
            .track_focus(&self.focus_handle)
            .on_modifiers_changed(cx.listener(Self::modifiers_changed))
            .on_mouse_down_out(cx.listener(Self::pressed_outside))
            .children(buttons)
            .children(self.overlay(window, cx))
    }
}
