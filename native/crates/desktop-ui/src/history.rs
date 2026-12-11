use desktop_state::RepositoryState;
use gpui_kit::{App, Context, Entity, IntoElement, Render, Styled, Window, div};

pub(crate) struct HistorySidebar {
    _repository: Entity<RepositoryState>,
}

impl HistorySidebar {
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

impl Render for HistorySidebar {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<'_, Self>) -> impl IntoElement {
        div().flex_1().min_h_0()
    }
}

pub(crate) struct HistoryPane {
    _repository: Entity<RepositoryState>,
}

impl HistoryPane {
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

impl Render for HistoryPane {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<'_, Self>) -> impl IntoElement {
        div().flex_1().min_h_0()
    }
}

pub(crate) const fn init(_cx: &mut App) {}
