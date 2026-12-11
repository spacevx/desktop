use desktop_kit::Theme;
use gpui_kit::{App, Context, IntoElement, Render, Styled, Window, div};

pub(crate) struct Toolbar;

impl Toolbar {
    pub(crate) const fn new(_window: &mut Window, _cx: &mut Context<'_, Self>) -> Self {
        Self
    }
}

impl Render for Toolbar {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let tokens = Theme::tokens(cx);
        div()
            .flex()
            .flex_none()
            .w_full()
            .h(tokens.toolbar_height)
            .bg(tokens.toolbar_background_color)
    }
}

pub(crate) const fn init(_cx: &mut App) {}
