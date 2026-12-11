use desktop_kit::{ListHandle, Theme};
use desktop_state::RepositoryState;
use gpui_kit::{
    AnyElement, AppContext, Context, Entity, InteractiveElement, IntoElement, ParentElement,
    Render, Styled, Subscription, Window, div,
};

use super::{
    blank_slates, commit_drag,
    commit_list::{commit_list, extend_on_key},
    compare::CompareView,
    compare_empty::up_to_date,
    compare_tabs::comparison_tabs,
    merge_call_to_action::{self, MergeCallToAction},
};

pub(crate) struct HistorySidebar {
    repository: Entity<RepositoryState>,
    list: ListHandle,
    compare: Entity<CompareView>,
    merge_call_to_action: Entity<MergeCallToAction>,
    _subscription: Subscription,
}

impl HistorySidebar {
    pub(crate) fn new(
        repository: Entity<RepositoryState>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let compare = cx.new(|cx| CompareView::new(repository.clone(), window, cx));
        let merge_call_to_action = cx.new(|cx| MergeCallToAction::new(repository.clone(), cx));
        Self {
            list: ListHandle::new(cx),
            _subscription: cx.observe(&repository, |_, _, cx| cx.notify()),
            repository,
            compare,
            merge_call_to_action,
        }
    }

    fn commits(&self, window: &Window, cx: &mut Context<'_, Self>) -> AnyElement {
        let tokens = Theme::tokens(cx);
        let state = self.repository.read(cx);
        let history = state.history();
        let comparison = state.compare().form.comparison().cloned();
        let is_empty = history.has_loaded() && history.commit_shas().is_empty();
        let has_call_to_action = merge_call_to_action::is_shown(state);
        let list = match (&comparison, is_empty) {
            (Some(comparison), true) => up_to_date(comparison, tokens),
            (None, true) => blank_slates::no_history(tokens),
            (_, false) => commit_list(&self.repository, &self.list, cx).into_any_element(),
        };
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .capture_key_down(commit_drag::on_keyboard_key(
                self.repository.clone(),
                self.list.clone(),
            ))
            .capture_key_down(extend_on_key(self.repository.clone(), self.list.clone()))
            .children(
                comparison
                    .as_ref()
                    .map(|comparison| comparison_tabs(&self.repository, comparison, cx)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .child(commit_drag::drop_area(list, &self.repository, &self.list)),
            )
            .children(commit_drag::keyboard_layer(&self.list, window, cx))
            .children(has_call_to_action.then(|| self.merge_call_to_action.clone()))
            .into_any_element()
    }
}

impl Render for HistorySidebar {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let is_branch_list_shown = self.compare.read(cx).is_branch_list_shown();
        let commits = (!is_branch_list_shown).then(|| self.commits(window, cx));
        div()
            .id("history-sidebar")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(self.compare.clone())
            .children(commits)
    }
}
