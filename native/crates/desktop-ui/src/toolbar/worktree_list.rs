use std::{cell::RefCell, collections::HashMap, path::PathBuf, rc::Rc};

use desktop_kit::{
    Button, FilterList, FilterListEvent, FilterListGroup, FilterListItem, FilteredItem, RowContext,
    Theme, TooltipDirection, TooltipExt, highlighted_text,
    icons::{icon, octicons},
    tokens::{Tokens, worktrees as metrics},
};
use desktop_models::WorktreeEntry;
use desktop_state::{AppState, Foldout, RepositoryState, group_worktrees, worktree_tooltip};
use gpui_kit::{
    AnyElement, App, AppContext, Context, Entity, InteractiveElement, IntoElement, MouseButton,
    ParentElement, Render, SharedString, Styled, Subscription, Window, div, prelude::FluentBuilder,
    relative,
};

use super::{
    row_colors::RowColors,
    worktree_menu::{self, MenuSource, WorktreeAction},
};

const FILTER_PLACEHOLDER: &str = "Filter";
const NEW_WORKTREE_LABEL: &str = "New worktree";
const NO_RESULTS: &str = "No worktrees found";
const MISSING_INDICATOR: &str = "(missing)";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Shown {
    worktrees: Vec<WorktreeEntry>,
    current: Option<PathBuf>,
}

#[derive(Default)]
struct RowData {
    worktrees: HashMap<SharedString, WorktreeEntry>,
    current: Option<PathBuf>,
}

type Rows = Rc<RefCell<RowData>>;

pub(crate) struct WorktreeList {
    repository: Entity<RepositoryState>,
    filter_list: Entity<FilterList>,
    rows: Rows,
    shown: Shown,
    _subscriptions: [Subscription; 2],
}

fn row_id(worktree: &WorktreeEntry) -> SharedString {
    SharedString::from(worktree.path.to_string_lossy().into_owned())
}

fn glyph(
    worktree: &WorktreeEntry,
    is_current: bool,
    colors: RowColors,
    tokens: &Tokens,
) -> AnyElement {
    let (symbol, color) = if is_current {
        (octicons::CHECK, colors.text)
    } else if worktree.is_prunable {
        (octicons::ALERT, colors.secondary)
    } else {
        (octicons::FILE_DIRECTORY, colors.secondary)
    };
    div()
        .flex()
        .flex_none()
        .w(metrics::WORKTREE_ICON_WIDTH)
        .mr(tokens.spacing_half)
        .child(icon(symbol, metrics::WORKTREE_ICON_HEIGHT).text_color(color))
        .into_any_element()
}

fn row(
    rows: &RowData,
    filtered: &FilteredItem,
    context: RowContext,
    tokens: &Tokens,
) -> AnyElement {
    let Some(worktree) = rows.worktrees.get(&filtered.item.id) else {
        return div().into_any_element();
    };
    let colors = RowColors::of(context, tokens);
    let is_current = rows.current.as_ref() == Some(&worktree.path);
    let is_missing = worktree.is_prunable;
    let name = div()
        .min_w_0()
        .max_w(relative(metrics::WORKTREE_NAME_MAXIMUM_WIDTH))
        .mr(tokens.spacing_half)
        .when(!is_missing, |name| {
            name.flex_grow(metrics::WORKTREE_NAME_FLEX_GROW)
        })
        .truncate()
        .child(highlighted_text(filtered));
    let secondary = |element: gpui_kit::Div| {
        element
            .mr(tokens.spacing_half)
            .text_size(tokens.font_size_sm)
            .text_color(colors.secondary)
    };
    let missing = is_missing.then(|| secondary(div().flex_none()).child(MISSING_INDICATOR));
    let description = secondary(div().flex_1().min_w_0())
        .text_right()
        .whitespace_nowrap()
        .truncate()
        .child(worktree.description());
    let menu_target = worktree.clone();
    div()
        .id(SharedString::from(format!("worktree-{}", filtered.item.id)))
        .flex()
        .flex_row()
        .items_center()
        .size_full()
        .min_w_0()
        .px(tokens.spacing)
        .child(glyph(worktree, is_current, colors, tokens))
        .child(name)
        .children(missing)
        .child(description)
        .with_tooltip(worktree_tooltip(worktree), TooltipDirection::South)
        .on_mouse_down(MouseButton::Right, move |_event, window, cx| {
            worktree_menu::open(&menu_target, MenuSource::Row, window, cx);
        })
        .into_any_element()
}

fn no_results(tokens: &Tokens) -> AnyElement {
    div()
        .w_full()
        .p(tokens.spacing)
        .text_center()
        .text_color(tokens.text_secondary_color)
        .child(NO_RESULTS)
        .into_any_element()
}

fn new_worktree_button() -> AnyElement {
    Button::new("new-worktree-button", NEW_WORKTREE_LABEL)
        .on_click(|_event, _window, cx| worktree_menu::perform(WorktreeAction::Create, cx))
        .into_any_element()
}

fn filter_groups(worktrees: &[WorktreeEntry]) -> Vec<FilterListGroup> {
    group_worktrees(worktrees)
        .into_iter()
        .map(|group| FilterListGroup {
            header: Some(SharedString::new_static(group.kind.label())),
            items: group
                .worktrees
                .iter()
                .map(|worktree| FilterListItem {
                    id: row_id(worktree),
                    text: SharedString::from(worktree.display_name()),
                })
                .collect(),
        })
        .collect()
}

impl WorktreeList {
    pub(crate) fn new(
        repository: Entity<RepositoryState>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let rows = Rows::default();
        let filter_list = cx.new(|cx| {
            FilterList::new(FILTER_PLACEHOLDER, metrics::WORKTREE_ROW_HEIGHT, window, cx)
        });
        let shown_rows = Rc::clone(&rows);
        filter_list.update(cx, |list, _| {
            list.set_item_renderer(move |filtered, context, _, cx| {
                row(&shown_rows.borrow(), filtered, context, Theme::tokens(cx))
            });
            list.set_no_results_renderer(|_, cx| no_results(Theme::tokens(cx)));
            list.set_post_filter(|_, _| new_worktree_button());
        });
        let mut list = Self {
            _subscriptions: [
                cx.observe(&repository, |this, _, cx| this.sync(cx)),
                cx.subscribe(&filter_list, Self::on_list_event),
            ],
            repository,
            filter_list,
            rows,
            shown: Shown::default(),
        };
        list.sync(cx);
        list
    }

    pub(crate) fn focus_filter(&self, window: &mut Window, cx: &mut App) {
        self.filter_list
            .update(cx, |list, cx| list.focus_filter(window, cx));
    }

    pub(crate) fn clear_filter(&self, window: &mut Window, cx: &mut App) {
        self.filter_list
            .update(cx, |list, cx| list.clear_filter(window, cx));
    }

    fn sync(&mut self, cx: &mut Context<'_, Self>) {
        let repository = self.repository.read(cx);
        let shown = Shown {
            worktrees: repository.worktrees().to_vec(),
            current: repository
                .current_worktree()
                .map(|worktree| worktree.path.clone()),
        };
        if shown == self.shown {
            return;
        }
        self.shown = shown;
        {
            let mut rows = self.rows.borrow_mut();
            rows.current.clone_from(&self.shown.current);
            rows.worktrees = self
                .shown
                .worktrees
                .iter()
                .map(|worktree| (row_id(worktree), worktree.clone()))
                .collect();
        }
        let groups = filter_groups(&self.shown.worktrees);
        self.filter_list
            .update(cx, |list, cx| list.set_groups(groups, cx));
        cx.notify();
    }

    fn on_list_event(
        &mut self,
        _list: Entity<FilterList>,
        event: &FilterListEvent,
        cx: &mut Context<'_, Self>,
    ) {
        let id = match event {
            FilterListEvent::ItemClicked(id) => id,
            FilterListEvent::SelectionChanged(_) => return,
        };
        let Some(worktree) = self.rows.borrow().worktrees.get(id).cloned() else {
            return;
        };
        let is_current = self.shown.current.as_ref() == Some(&worktree.path);
        AppState::global(cx).update(cx, |state, cx| {
            state.close_foldout(Foldout::Worktree, cx);
            if worktree.is_prunable {
                state.request_delete_worktree(worktree.path, None, cx);
            } else if !is_current {
                state.switch_worktree(worktree, cx).detach();
            }
        });
    }
}

impl Render for WorktreeList {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<'_, Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .size_full()
            .min_h_0()
            .child(self.filter_list.clone())
    }
}
