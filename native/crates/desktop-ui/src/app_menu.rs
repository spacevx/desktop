use gpui_kit::{Context, Empty, IntoElement, Render, Window};

pub(crate) struct AppMenuBar;

impl AppMenuBar {
    pub(crate) const fn new(_window: &mut Window, _cx: &mut Context<'_, Self>) -> Self {
        Self
    }
}

impl Render for AppMenuBar {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<'_, Self>) -> impl IntoElement {
        Empty
    }
}
