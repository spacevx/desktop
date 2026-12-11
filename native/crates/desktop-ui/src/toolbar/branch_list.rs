mod context_menu;
mod no_branches;

use std::{cell::RefCell, collections::HashMap, rc::Rc, time::SystemTime};

use desktop_kit::{
    Button, FilterList, FilterListEvent, FilterListGroup, FilterListItem, FilteredItem, RowContext,
    Theme, highlighted_text,
    icons::{icon, octicons},
    tokens::{Tokens, toolbar as metrics},
};
use desktop_models::{Branch, BranchKind, CommitSha};
use desktop_state::{
    AppState, BranchGroup, BranchPopup, BranchTipDates, DraggedCommits, Foldout, Popup,
    RepositoryState, Services, group_branches, load_branch_tip_dates, relative_time, unique_tips,
};
use gpui_kit::{
    AnyElement, App, AppContext, ClickEvent, Context, Div, Entity, InteractiveElement, IntoElement,
    MouseButton, MouseDownEvent, ParentElement, Render, SharedString, Styled, Subscription, Task,
    WeakEntity, Window, div, relative,
};

use self::no_branches::no_branches;
use super::row_colors::RowColors;
use crate::history::{hover_branch, take_dropped_commits};

const FILTER_PLACEHOLDER: &str = "Filter";
const NEW_BRANCH_LABEL: &str = "New branch";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Shown {
    branches: Vec<Branch>,
    recent: Vec<Branch>,
    default_branch: Option<Branch>,
    current: Option<Branch>,
}

#[derive(Default)]
struct RowData {
    branches: HashMap<SharedString, Branch>,
    current: Option<Branch>,
    dates: BranchTipDates,
}

type Rows = Rc<RefCell<RowData>>;

pub(crate) struct BranchList {
    repository: Entity<RepositoryState>,
    filter_list: Entity<FilterList>,
    rows: Rows,
    shown: Shown,
    dated_tips: Vec<CommitSha>,
    dates_task: Option<Task<()>>,
    _subscriptions: [Subscription; 2],
}

fn is_current(branch: &Branch, current: Option<&Branch>) -> bool {
    branch.kind == BranchKind::Local && current.is_some_and(|current| current.name == branch.name)
}

fn row(
    rows: &RowData,
    branch: &Branch,
    filtered: &FilteredItem,
    context: RowContext,
    tokens: &Tokens,
) -> Div {
    let RowColors { text, secondary } = RowColors::of(context, tokens);
    let symbol = if is_current(branch, rows.current.as_ref()) {
        octicons::CHECK
    } else {
        octicons::GIT_BRANCH
    };
    let last_commit = rows
        .dates
        .get(&branch.tip)
        .map(|date| relative_time(*date, SystemTime::now()).text);
    let glyph = div()
        .flex()
        .flex_none()
        .w(metrics::LIST_ICON_WIDTH)
        .mr(tokens.spacing_half)
        .child(icon(symbol, metrics::ICON_HEIGHT).text_color(text));
    let name = div()
        .min_w_0()
        .max_w(relative(metrics::BRANCH_NAME_MAXIMUM_WIDTH))
        .mr(tokens.spacing_half)
        .truncate()
        .child(highlighted_text(filtered));
    let description = div()
        .flex_1()
        .mr(tokens.spacing_half)
        .text_right()
        .whitespace_nowrap()
        .text_size(tokens.font_size_sm)
        .text_color(secondary)
        .children(last_commit);
    div()
        .flex()
        .flex_row()
        .items_center()
        .size_full()
        .min_w_0()
        .px(tokens.spacing)
        .child(glyph)
        .child(name)
        .child(description)
}

fn create_branch_click(
    list: WeakEntity<BranchList>,
) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    move |_, _, cx| {
        list.update(cx, |list, cx| list.create_branch(cx)).ok();
    }
}

fn menu_click(
    list: WeakEntity<BranchList>,
    branch: Branch,
) -> impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static {
    move |_, window, cx| {
        if let Some(list) = list.upgrade() {
            let repository = list.read(cx).repository.clone();
            context_menu::open(&branch, repository, window, cx);
        }
    }
}

fn drop_on_branch(
    list: WeakEntity<BranchList>,
    branch: Branch,
) -> impl Fn(&DraggedCommits, &mut Window, &mut App) + 'static {
    move |payload, _, cx| {
        let commits = take_dropped_commits(payload, cx);
        let Some(list) = list.upgrade() else {
            return;
        };
        let list = list.read(cx);
        if is_current(&branch, list.shown.current.as_ref()) {
            return;
        }
        let repository = list.repository.clone();
        AppState::global(cx).update(cx, |state, cx| state.close_foldout(Foldout::Branch, cx));
        let target = branch.clone();
        repository.update(cx, |repository, cx| {
            repository.start_cherry_pick_with_branch(target, commits, cx);
        });
    }
}

fn item_renderer(
    rows: Rows,
    list: WeakEntity<BranchList>,
) -> impl Fn(&FilteredItem, RowContext, &mut Window, &mut App) -> AnyElement + 'static {
    move |filtered, context, _, cx| {
        let rows = rows.borrow();
        let Some(branch) = rows.branches.get(&filtered.item.id) else {
            return div().into_any_element();
        };
        let name = branch.name.as_str().to_owned();
        row(&rows, branch, filtered, context, Theme::tokens(cx))
            .on_mouse_down(MouseButton::Right, menu_click(list.clone(), branch.clone()))
            .on_drag_move::<DraggedCommits>(move |event, window, cx| {
                hover_branch(&name, event, window, cx);
            })
            .on_drop(drop_on_branch(list.clone(), branch.clone()))
            .into_any_element()
    }
}

fn filter_groups(groups: &[BranchGroup]) -> Vec<FilterListGroup> {
    groups
        .iter()
        .filter(|group| !group.branches.is_empty())
        .map(|group| FilterListGroup {
            header: Some(SharedString::new_static(group.kind.label())),
            items: group
                .branches
                .iter()
                .map(|branch| FilterListItem {
                    id: SharedString::from(branch.reference.clone()),
                    text: SharedString::from(branch.name.as_str().to_owned()),
                })
                .collect(),
        })
        .collect()
}

impl BranchList {
    pub(crate) fn new(
        repository: Entity<RepositoryState>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let rows = Rows::default();
        let filter_list = cx
            .new(|cx| FilterList::new(FILTER_PLACEHOLDER, metrics::BRANCH_ROW_HEIGHT, window, cx));
        let this = cx.weak_entity();
        let renderer = item_renderer(Rc::clone(&rows), this.clone());
        filter_list.update(cx, |list, _| {
            list.set_item_renderer(renderer);
            let blank_slate = this.clone();
            list.set_no_results_renderer(move |_, cx| {
                no_branches(create_branch_click(blank_slate.clone()), Theme::tokens(cx))
            });
            list.set_post_filter(move |_, _| {
                Button::new("new-branch-button", NEW_BRANCH_LABEL)
                    .on_click(create_branch_click(this.clone()))
                    .into_any_element()
            });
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
            dated_tips: Vec::new(),
            dates_task: None,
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

    pub(crate) fn select_current(&self, cx: &mut App) {
        let Some(current) = &self.shown.current else {
            return;
        };
        let reference = SharedString::from(current.reference.clone());
        self.filter_list
            .update(cx, |list, cx| list.select_item(&reference, cx));
    }

    fn create_branch(&self, cx: &mut Context<'_, Self>) {
        let initial_name = self.filter_list.read(cx).filter_text(cx).to_string();
        let popup = BranchPopup::CreateBranch {
            initial_name,
            target: None,
        };
        AppState::global(cx).update(cx, |state, cx| {
            state.show_popup(Popup::Branches(Box::new(popup)), cx);
        });
    }

    fn sync(&mut self, cx: &mut Context<'_, Self>) {
        let repository = self.repository.read(cx);
        let shown = Shown {
            branches: repository.branches().to_vec(),
            recent: repository.recent_branches().to_vec(),
            default_branch: repository.default_branch().cloned(),
            current: repository.tip().branch().cloned(),
        };
        if shown == self.shown {
            return;
        }
        self.shown = shown;
        let shown = &self.shown;
        let groups = group_branches(
            shown.default_branch.as_ref(),
            &shown.branches,
            &shown.recent,
        );
        {
            let mut rows = self.rows.borrow_mut();
            rows.current.clone_from(&shown.current);
            rows.branches = groups
                .iter()
                .flat_map(|group| &group.branches)
                .map(|branch| (SharedString::from(branch.reference.clone()), branch.clone()))
                .collect();
        }
        let current = shown
            .current
            .as_ref()
            .map(|current| SharedString::from(current.reference.clone()));
        self.filter_list.update(cx, |list, cx| {
            list.set_resting_item(current);
            list.set_groups(filter_groups(&groups), cx);
        });
        self.load_dates(&groups, cx);
        cx.notify();
    }

    fn load_dates(&mut self, groups: &[BranchGroup], cx: &mut Context<'_, Self>) {
        let branches: Vec<Branch> = groups
            .iter()
            .flat_map(|group| group.branches.iter().cloned())
            .collect();
        let tips = unique_tips(&branches);
        if tips == self.dated_tips {
            return;
        }
        self.dated_tips.clone_from(&tips);
        let git = Services::get(cx).git;
        let repository = self.repository.read(cx).repository().clone();
        let work = cx
            .background_spawn(async move { load_branch_tip_dates(&git, &repository, &tips).await });
        self.dates_task = Some(cx.spawn(async move |this, cx| {
            let loaded = work.await;
            this.update(cx, |this, cx| match loaded {
                Ok(dates) => {
                    this.rows.borrow_mut().dates = dates;
                    this.filter_list.update(cx, |_, cx| cx.notify());
                }
                Err(error) => log::warn!("cannot date the branch tips: {error}"),
            })
            .ok();
        }));
    }

    fn on_list_event(
        &mut self,
        _list: Entity<FilterList>,
        event: &FilterListEvent,
        cx: &mut Context<'_, Self>,
    ) {
        let reference = match event {
            FilterListEvent::ItemClicked(reference) => reference,
            FilterListEvent::SelectionChanged(_) => return,
        };
        let Some(branch) = self.rows.borrow().branches.get(reference).cloned() else {
            return;
        };
        AppState::global(cx).update(cx, |state, cx| state.close_foldout(Foldout::Branch, cx));
        if !is_current(&branch, self.shown.current.as_ref()) {
            self.repository
                .update(cx, |repository, cx| repository.checkout_branch(branch, cx));
        }
    }
}

impl Render for BranchList {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<'_, Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .size_full()
            .min_h_0()
            .child(self.filter_list.clone())
    }
}
