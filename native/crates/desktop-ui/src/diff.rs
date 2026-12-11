use desktop_state::RepositoryState;
use gpui_kit::{Context, Entity, IntoElement, Render, Styled, Window, div};

pub(crate) struct ChangesPane {
    _repository: Entity<RepositoryState>,
}

impl ChangesPane {
    pub(crate) const fn new(
        repository: Entity<RepositoryState>,
        _window: &mut Window,
        _cx: &mut Context<'_, Self>,
    ) -> Self {
        Self {
            _repository: repository,
        }
    }
}

impl Render for ChangesPane {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<'_, Self>) -> impl IntoElement {
        div().flex_1()
    }
}
