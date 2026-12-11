mod branch_list;
mod branch_row;
mod rows;

use std::rc::Rc;

use desktop_kit::{FancyTextBox, ListHandle, Theme, icons::octicons};
use desktop_models::Branch;
use desktop_state::{
    BranchListVisibility, CompareBranches, ComparisonMode, RepositoryState, compare_placeholder,
};
use gpui_kit::{
    AppContext, Context, Entity, InteractiveElement, IntoElement, KeyDownEvent, ParentElement,
    Render, SharedString, Styled, Subscription, Window,
    base::input::{InputEvent, InputState},
    div,
    prelude::FluentBuilder,
};

use self::rows::{BranchRows, Direction, branch_id};

const FILTER_LABEL: &str = "Branch filter";
const UP_KEY: &str = "up";
const DOWN_KEY: &str = "down";
const ESCAPE_KEY: &str = "escape";

#[derive(Clone, Debug, PartialEq, Eq)]
struct Synced {
    branches: CompareBranches,
    filter_text: String,
    compared: Option<SharedString>,
    branch_list: BranchListVisibility,
}

pub(super) struct CompareView {
    repository: Entity<RepositoryState>,
    input: Entity<InputState>,
    list: ListHandle,
    rows: Rc<BranchRows>,
    focused: Option<SharedString>,
    selected_row: Option<usize>,
    synced: Option<Synced>,
    _subscriptions: [Subscription; 2],
}

impl CompareView {
    pub(super) fn new(
        repository: Entity<RepositoryState>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let input = cx.new(|cx| InputState::new(window, cx));
        let subscriptions = [
            cx.observe_in(&repository, window, |this, _, window, cx| {
                this.sync(window, cx);
            }),
            cx.subscribe_in(&input, window, Self::on_input_event),
        ];
        let mut this = Self {
            repository,
            input,
            list: ListHandle::new(cx),
            rows: Rc::default(),
            focused: None,
            selected_row: None,
            synced: None,
            _subscriptions: subscriptions,
        };
        this.sync(window, cx);
        this
    }

    pub(super) fn is_branch_list_shown(&self) -> bool {
        self.synced
            .as_ref()
            .is_some_and(|synced| synced.branch_list == BranchListVisibility::Shown)
    }

    fn sync(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let state = self.repository.read(cx);
        let compare = state.compare();
        let synced = Synced {
            branches: state.compare_branches(),
            filter_text: compare.filter_text.clone(),
            compared: compare
                .form
                .comparison()
                .map(|comparison| branch_id(&comparison.branch)),
            branch_list: compare.branch_list,
        };
        let placeholder = compare_placeholder(&synced.branches, &compare.form).unwrap_or_default();
        let previous = self.synced.as_ref();
        if previous == Some(&synced) {
            return;
        }
        let has_new_comparison =
            previous.is_none_or(|previous| previous.compared != synced.compared);
        let has_new_rows = previous.is_none_or(|previous| {
            previous.branches != synced.branches || previous.filter_text != synced.filter_text
        });
        let has_new_visibility =
            previous.is_none_or(|previous| previous.branch_list != synced.branch_list);
        Self::update_input(&self.input, &synced, placeholder, window, cx);
        if has_new_comparison {
            self.focused.clone_from(&synced.compared);
        }
        if has_new_rows {
            self.rows = Rc::new(BranchRows::new(&synced.branches, &synced.filter_text));
        }
        let visibility = synced.branch_list;
        self.synced = Some(synced);
        self.refresh_selection();
        if has_new_visibility {
            self.follow_branch_list(visibility, window, cx);
        }
        cx.notify();
    }

    fn update_input(
        input: &Entity<InputState>,
        synced: &Synced,
        placeholder: &str,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let text = synced.filter_text.clone();
        let is_disabled = synced.branches.is_empty();
        input.update(cx, |input, cx| {
            if input.value().as_ref() != text {
                input.set_value(text, window, cx);
            }
            input.set_placeholder(placeholder.to_owned(), window, cx);
            input.set_disabled(is_disabled, cx);
        });
    }

    fn is_input_focused(&self, window: &Window, cx: &Context<'_, Self>) -> bool {
        self.input
            .read(cx)
            .presentation()
            .focus_handle()
            .is_focused(window)
    }

    fn follow_branch_list(
        &self,
        visibility: BranchListVisibility,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        match visibility {
            BranchListVisibility::Shown => {
                self.input.update(cx, |input, cx| input.focus(window, cx));
            }
            BranchListVisibility::Hidden => {
                if self.is_input_focused(window, cx) {
                    window.blur(cx);
                }
            }
        }
    }

    fn filter_text(&self) -> &str {
        self.synced
            .as_ref()
            .map_or("", |synced| synced.filter_text.as_str())
    }

    fn refresh_selection(&mut self) {
        self.selected_row = self
            .rows
            .selected_row(self.focused.as_ref(), self.filter_text());
        self.focused = self
            .selected_row
            .and_then(|row| self.rows.branch_at(row))
            .map(branch_id);
        if let Some(row) = self.selected_row {
            self.list.reveal(row);
        }
    }

    fn select_row(&mut self, row: usize, cx: &mut Context<'_, Self>) {
        let Some(branch) = self.rows.branch_at(row) else {
            return;
        };
        self.focused = Some(branch_id(branch));
        self.selected_row = Some(row);
        self.list.reveal(row);
        cx.notify();
    }

    fn focused_branch(&self) -> Option<Branch> {
        self.selected_row
            .and_then(|row| self.rows.branch_at(row))
            .cloned()
    }

    fn on_input_event(
        &mut self,
        input: &Entity<InputState>,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        match event {
            InputEvent::Change => {
                let text = input.read(cx).value();
                if text.is_empty() {
                    self.focused = None;
                }
                self.repository.update(cx, |repository, cx| {
                    repository.set_compare_filter_text(&text, cx);
                });
            }
            InputEvent::Focus => self.repository.update(cx, |repository, cx| {
                repository.set_compare_branch_list(BranchListVisibility::Shown, cx);
            }),
            InputEvent::PressEnter { .. } => self.submit(window, cx),
            InputEvent::Blur => {}
        }
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if !self.rows.has_items() {
            return;
        }
        let branch = self.focused_branch();
        self.repository.update(cx, |repository, cx| match branch {
            None => repository.view_history(cx),
            Some(branch) => compare_with(repository, branch, cx),
        });
        window.blur(cx);
    }

    fn compare_row(&mut self, row: usize, cx: &mut Context<'_, Self>) {
        let Some(branch) = self.rows.branch_at(row).cloned() else {
            return;
        };
        self.focused = None;
        self.repository.update(cx, |repository, cx| {
            compare_with(repository, branch, cx);
        });
    }

    fn handle_escape(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.focused = None;
        self.repository.update(cx, |repository, cx| {
            repository.set_compare_filter_text("", cx);
            repository.view_history(cx);
        });
        window.blur(cx);
    }

    fn on_filter_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let direction = match event.keystroke.key.as_str() {
            DOWN_KEY => Direction::Down,
            UP_KEY => Direction::Up,
            ESCAPE_KEY => {
                self.handle_escape(window, cx);
                return cx.stop_propagation();
            }
            _ => return,
        };
        if let Some(row) = self.rows.next_item(self.selected_row, direction) {
            self.select_row(row, cx);
            self.list.focus(window, cx);
        }
        cx.stop_propagation();
    }

    fn on_list_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let edge = match event.keystroke.key.as_str() {
            UP_KEY => self.rows.first_item(),
            DOWN_KEY => self.rows.last_item(),
            _ => return,
        };
        if self.selected_row.is_some() && self.selected_row == edge {
            self.input.update(cx, |input, cx| input.focus(window, cx));
            cx.stop_propagation();
        }
    }

    fn filter_box(&self, cx: &mut Context<'_, Self>) -> impl IntoElement + use<> {
        let tokens = Theme::tokens(cx);
        let view = cx.weak_entity();
        let text_box = FancyTextBox::new(
            "compare-branch-filter",
            &self.input,
            octicons::GIT_BRANCH,
            FILTER_LABEL,
        )
        .on_clear(move |window, cx| {
            view.update(cx, |this, cx| this.handle_escape(window, cx))
                .ok();
        });
        div()
            .flex()
            .flex_none()
            .p(tokens.spacing_half)
            .bg(tokens.box_alt_background_color)
            .border_b(tokens.base_border.width)
            .border_color(tokens.base_border.color)
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .capture_key_down(cx.listener(Self::on_filter_key))
                    .child(text_box),
            )
    }
}

fn compare_with(
    repository: &mut RepositoryState,
    branch: Branch,
    cx: &mut Context<'_, RepositoryState>,
) {
    repository.set_compare_filter_text(branch.name.as_str(), cx);
    repository.set_compare_branch_list(BranchListVisibility::Hidden, cx);
    repository.compare_to_branch(branch, ComparisonMode::Behind, cx);
}

impl Render for CompareView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let is_shown = self.is_branch_list_shown();
        let filter_box = self.filter_box(cx);
        let list = is_shown.then(|| self.branch_list(cx));
        div()
            .id("compare-view")
            .flex()
            .flex_col()
            .when(is_shown, |view| view.flex_1().min_h_0())
            .child(filter_box)
            .children(list)
    }
}
