use gpui_kit::{Context, Empty, IntoElement, Render, Window};

pub(crate) struct PopupLayer;

impl PopupLayer {
    pub(crate) const fn new(_window: &mut Window, _cx: &mut Context<'_, Self>) -> Self {
        Self
    }
}

impl Render for PopupLayer {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<'_, Self>) -> impl IntoElement {
        Empty
    }
}
