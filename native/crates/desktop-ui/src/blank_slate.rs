use gpui_kit::{Context, IntoElement, Render, Styled, Window, div};

pub(crate) struct BlankSlate;

impl BlankSlate {
    pub(crate) const fn new(_window: &mut Window, _cx: &mut Context<'_, Self>) -> Self {
        Self
    }
}

impl Render for BlankSlate {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<'_, Self>) -> impl IntoElement {
        div().flex_1()
    }
}
