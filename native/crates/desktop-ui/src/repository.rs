use desktop_kit::{Resizable, TabBar, Theme, tokens::repository as layout};
use desktop_state::{AppState, RepositorySection, RepositoryState, changed_files_counter};
use gpui_kit::{
    App, AppContext, Context, Entity, IntoElement, ParentElement, Pixels, Render, Styled,
    Subscription, Window, div, px,
};

use crate::{
    changes::{ChangesSidebar, StashPane},
    diff::ChangesPane,
    history::{HistoryPane, HistorySidebar},
};

const SECTIONS: [RepositorySection; 2] = [RepositorySection::Changes, RepositorySection::History];

const fn section_label(section: RepositorySection) -> &'static str {
    match section {
        RepositorySection::Changes => "Changes",
        RepositorySection::History => "History",
    }
}

fn section_counter(section: RepositorySection, repository: &RepositoryState) -> Option<String> {
    match section {
        RepositorySection::Changes => {
            changed_files_counter(repository.changes().working_directory().files().len())
        }
        RepositorySection::History => None,
    }
}

pub(crate) struct RepositoryView {
    repository: Entity<RepositoryState>,
    changes_sidebar: Entity<ChangesSidebar>,
    changes_pane: Entity<ChangesPane>,
    stash_pane: Entity<StashPane>,
    history_sidebar: Entity<HistorySidebar>,
    history_pane: Entity<HistoryPane>,
    _subscriptions: [Subscription; 2],
}

impl RepositoryView {
    pub(crate) fn new(
        repository: Entity<RepositoryState>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let app_state = AppState::global(cx);
        Self {
            changes_sidebar: cx.new(|cx| ChangesSidebar::new(repository.clone(), window, cx)),
            changes_pane: cx.new(|cx| ChangesPane::new(repository.clone(), window, cx)),
            stash_pane: cx.new(|cx| StashPane::new(repository.clone(), cx)),
            history_sidebar: cx.new(|cx| HistorySidebar::new(repository.clone(), window, cx)),
            history_pane: cx.new(|cx| HistoryPane::new(repository.clone(), window, cx)),
            _subscriptions: [
                cx.observe(&repository, |_, _, cx| cx.notify()),
                cx.observe(&app_state, |_, _, cx| cx.notify()),
            ],
            repository,
        }
    }

    fn tabs(&self, selected: RepositorySection, cx: &App) -> TabBar {
        let repository = self.repository.clone();
        let selected_index = SECTIONS
            .iter()
            .position(|section| *section == selected)
            .unwrap_or_default();
        SECTIONS
            .iter()
            .fold(TabBar::new("repository-sections"), |tabs, section| {
                let label = section_label(*section);
                match section_counter(*section, self.repository.read(cx)) {
                    Some(counter) => tabs.tab_with_counter(label, counter),
                    None => tabs.tab(label),
                }
            })
            .selected_index(selected_index)
            .on_tab_clicked(move |index, _, cx| {
                if let Some(section) = SECTIONS.get(index).copied() {
                    repository.update(cx, |repository, cx| repository.select_section(section, cx));
                }
            })
    }

    fn sidebar(&self, width: Pixels, maximum: Pixels, cx: &App) -> Resizable {
        let tokens = Theme::tokens(cx);
        let selected = self.repository.read(cx).selected_section();
        let content = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .border_r(tokens.base_border.width)
            .border_color(tokens.box_border_color)
            .child(self.tabs(selected, cx));
        let content = match selected {
            RepositorySection::Changes => content.child(self.changes_sidebar.clone()),
            RepositorySection::History => content.child(self.history_sidebar.clone()),
        };
        Resizable::new("repository-sidebar", width)
            .minimum_width(layout::SIDEBAR_MINIMUM_WIDTH)
            .maximum_width(maximum)
            .on_resize(|width, _, cx| {
                AppState::global(cx).update(cx, |state, cx| {
                    state.set_sidebar_width(f32::from(width), cx);
                });
            })
            .on_reset(|_, cx| {
                AppState::global(cx).update(cx, AppState::reset_sidebar_width);
            })
            .child(content)
    }
}

impl Render for RepositoryView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let tokens = Theme::tokens(cx);
        let selected = self.repository.read(cx).selected_section();
        let stored_width = px(AppState::global(cx).read(cx).sidebar_width());
        let available = window.viewport_size().width - layout::TOOLBAR_BUTTONS_MINIMUM_WIDTH;
        let maximum = available.max(layout::SIDEBAR_MINIMUM_WIDTH);
        let width = stored_width.clamp(layout::SIDEBAR_MINIMUM_WIDTH, maximum);
        let content = div().flex().flex_col().flex_1().min_w_0().h_full();
        let is_stash_shown = self.repository.read(cx).stash().is_shown();
        let content = match selected {
            RepositorySection::Changes if is_stash_shown => content.child(self.stash_pane.clone()),
            RepositorySection::Changes => content.child(self.changes_pane.clone()),
            RepositorySection::History => content.child(self.history_pane.clone()),
        };
        div()
            .flex()
            .flex_row()
            .flex_1()
            .min_h_0()
            .bg(tokens.background_color)
            .child(self.sidebar(width, maximum, cx))
            .child(content)
    }
}
