use desktop_kit::{
    Theme,
    icons::{icon, octicons},
    tokens::window as chrome,
};
use gpui_kit::{
    App, Entity, InteractiveElement, IntoElement, ParentElement, RenderOnce, Styled, Window,
    WindowControlArea, div, prelude::FluentBuilder,
};

use super::window_controls::WindowControls;
use crate::app_menu::AppMenuBar;

const FULL_OPACITY: f32 = 1.0;

#[derive(IntoElement)]
pub(crate) struct TitleBar {
    menu_bar: Entity<AppMenuBar>,
}

impl TitleBar {
    pub(crate) const fn new(menu_bar: Entity<AppMenuBar>) -> Self {
        Self { menu_bar }
    }
}

impl RenderOnce for TitleBar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = Theme::tokens(cx);
        let icon_opacity = if window.is_window_active() {
            FULL_OPACITY
        } else {
            chrome::INACTIVE_OPACITY
        };
        let app_icon = icon(octicons::MARK_GITHUB, chrome::APP_ICON_HEIGHT)
            .mx(tokens.spacing)
            .text_color(tokens.toolbar_button_secondary_color)
            .opacity(icon_opacity);

        div()
            .id("desktop-app-title-bar")
            .flex()
            .flex_row()
            .flex_none()
            .w_full()
            .h(tokens.win32_title_bar_height)
            .bg(tokens.win32_title_bar_background_color)
            .border_b_1()
            .border_color(chrome::TITLE_BAR_BORDER_COLOR)
            .child(
                div()
                    .flex()
                    .flex_none()
                    .h_full()
                    .items_center()
                    .window_control_area(WindowControlArea::Drag)
                    .child(app_icon),
            )
            .child(self.menu_bar)
            .child(
                div()
                    .flex_1()
                    .h_full()
                    .window_control_area(WindowControlArea::Drag),
            )
            .when(!window.is_fullscreen(), |title_bar| {
                title_bar.child(WindowControls)
            })
    }
}
