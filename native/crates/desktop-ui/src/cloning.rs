use gpui_kit::{Context, IntoElement, Render, Styled, Window, div};

pub(crate) struct CloningRepositoryView;

impl CloningRepositoryView {
    pub(crate) const fn new(_window: &mut Window, _cx: &mut Context<'_, Self>) -> Self {
        Self
    }
}

impl Render for CloningRepositoryView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<'_, Self>) -> impl IntoElement {
        div().flex_1()
    }
}
