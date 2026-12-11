mod menu;

use std::{cell::RefCell, collections::HashMap, rc::Rc};

use desktop_kit::{
    Button, FilterList, FilterListEvent, FilterListGroup, FilterListItem, FilteredItem, RowContext,
    Theme, TooltipDirection, TooltipExt, highlighted_text,
    icons::{icon, octicons},
    tokens::{Tokens, toolbar as metrics},
};
use desktop_models::Repository;
use desktop_state::{
    AppState, Foldout, Popup, RepositoryGroup, RepositoryListItem, group_repositories,
    repository_id_of_key,
};
use desktop_win::context_menu::{self, Entry, MenuOwner};
use gpui_kit::{
    AnyElement, App, AppContext, Context, Entity, FontWeight, InteractiveElement, IntoElement,
    MouseButton, ParentElement, Render, Result, SharedString, Styled, Subscription, TaskExt,
    WeakEntity, Window, div, prelude::FluentBuilder,
};

pub(in crate::toolbar) use self::menu::open as open_repository_menu;
use super::{repository_button::repository_icon, row_colors::RowColors};

const FILTER_PLACEHOLDER: &str = "Filter";
const ADD_LABEL: &str = "Add";
const NO_RESULTS: &str = "Sorry, I can't find that repository";
const ADD_MENU: [&str; 3] = [
    "Clone repository…",
    "Create new repository…",
    "Add existing repository…",
];

type Rows = Rc<RefCell<HashMap<SharedString, RepositoryListItem>>>;

pub(crate) struct RepositoryList {
    filter_list: Entity<FilterList>,
    rows: Rows,
    shown: Vec<Repository>,
    _subscriptions: [Subscription; 2],
}

fn popup_for(index: usize) -> Option<Popup> {
    match index {
        0 => Some(Popup::CloneRepository { url: None }),
        1 => Some(Popup::CreateRepository { path: None }),
        2 => Some(Popup::AddExistingRepository { path: None }),
        _ => None,
    }
}

fn menu_entries() -> Vec<Entry> {
    ADD_MENU
        .iter()
        .map(|label| Entry::Item {
            label: (*label).to_owned(),
            availability: context_menu::Availability::Enabled,
        })
        .collect()
}

fn tooltip_of(repository: &Repository) -> String {
    let alias = repository
        .alias
        .as_ref()
        .map_or_default(|alias| format!(" ({alias})"));
    format!(
        "{}{alias}\n{}",
        repository.display_name(),
        repository.path.as_path().display()
    )
}

fn row(
    item: &RepositoryListItem,
    filtered: &FilteredItem,
    context: RowContext,
    tokens: &Tokens,
) -> AnyElement {
    let RowColors { text, secondary } = RowColors::of(context, tokens);
    let glyph = icon(repository_icon(&item.repository), metrics::ICON_HEIGHT)
        .mr(tokens.spacing_half)
        .text_color(text);
    let prefix = item
        .owner_prefix()
        .map(|prefix| div().flex_none().text_color(secondary).child(prefix));
    let name = div()
        .min_w_0()
        .truncate()
        .when(item.repository.alias.is_some(), Styled::italic)
        .child(highlighted_text(filtered));
    div()
        .id(SharedString::from(format!("repository-{}", item.key)))
        .flex()
        .flex_row()
        .items_center()
        .size_full()
        .px(tokens.spacing)
        .child(glyph)
        .children(prefix)
        .child(name)
        .on_mouse_down(MouseButton::Right, {
            let repository = item.repository.clone();
            move |_, window, cx| open_repository_menu(repository.clone(), window, cx)
        })
        .with_tooltip(tooltip_of(&item.repository), TooltipDirection::South)
        .into_any_element()
}

fn group_header(header: &SharedString, tokens: &Tokens) -> AnyElement {
    div()
        .size_full()
        .px(tokens.spacing)
        .pt(tokens.spacing)
        .font_weight(FontWeight(f32::from(tokens.font_weight_semibold)))
        .truncate()
        .child(header.clone())
        .into_any_element()
}

fn no_results(tokens: &Tokens) -> AnyElement {
    div()
        .w_full()
        .p(tokens.spacing)
        .text_center()
        .font_weight(FontWeight(f32::from(tokens.font_weight_semibold)))
        .child(NO_RESULTS)
        .into_any_element()
}

fn filter_groups(groups: &[RepositoryGroup]) -> Vec<FilterListGroup> {
    groups
        .iter()
        .map(|group| FilterListGroup {
            header: Some(SharedString::from(group.kind.label().to_owned())),
            items: group
                .items
                .iter()
                .map(|item| FilterListItem {
                    id: SharedString::from(item.key.clone()),
                    text: SharedString::from(item.title.clone()),
                })
                .collect(),
        })
        .collect()
}

impl RepositoryList {
    pub(crate) fn new(window: &mut Window, cx: &mut Context<'_, Self>) -> Self {
        let app_state = AppState::global(cx);
        let rows = Rows::default();
        let filter_list = cx.new(|cx| {
            FilterList::new(
                FILTER_PLACEHOLDER,
                metrics::REPOSITORY_ROW_HEIGHT,
                window,
                cx,
            )
        });
        let this = cx.entity().downgrade();
        let shown_rows = Rc::clone(&rows);
        filter_list.update(cx, |list, _| {
            list.set_item_renderer(move |filtered, context, _, cx| {
                let tokens = Theme::tokens(cx);
                match shown_rows.borrow().get(&filtered.item.id) {
                    Some(item) => row(item, filtered, context, tokens),
                    None => div().into_any_element(),
                }
            });
            list.set_group_header_renderer(|header, _, cx| group_header(header, Theme::tokens(cx)));
            list.set_no_results_renderer(|_, cx| no_results(Theme::tokens(cx)));
            list.set_post_filter(move |_, cx| add_button(this.clone(), Theme::tokens(cx)));
        });
        let mut list = Self {
            _subscriptions: [
                cx.observe(&app_state, |this, _, cx| this.sync(cx)),
                cx.subscribe(&filter_list, |_, _, event, cx| on_list_event(event, cx)),
            ],
            filter_list,
            rows,
            shown: Vec::new(),
        };
        list.sync(cx);
        list
    }

    pub(crate) fn focus_filter(&self, window: &mut Window, cx: &mut App) {
        self.filter_list
            .update(cx, |list, cx| list.focus_filter(window, cx));
    }

    pub(crate) fn select_current(&self, cx: &mut App) {
        let selected = AppState::global(cx).read(cx).selected_repository_id();
        let key = selected.map(|id| SharedString::from(id.to_string()));
        self.filter_list.update(cx, |list, cx| {
            list.set_resting_item(key.clone());
            if let Some(key) = &key {
                list.select_item(key, cx);
            }
        });
    }

    fn sync(&mut self, cx: &mut Context<'_, Self>) {
        let state = AppState::global(cx);
        let state = state.read(cx);
        if self.shown == state.repositories() {
            return;
        }
        let selected = state.selected_repository_id();
        self.shown = state.repositories().to_vec();
        let groups = group_repositories(&self.shown, &[]);
        *self.rows.borrow_mut() = groups
            .iter()
            .flat_map(|group| &group.items)
            .map(|item| (SharedString::from(item.key.clone()), item.clone()))
            .collect();
        let key = selected.map(|id| SharedString::from(id.to_string()));
        self.filter_list.update(cx, |list, cx| {
            list.set_resting_item(key);
            list.set_groups(filter_groups(&groups), cx);
        });
        cx.notify();
    }

    fn show_add_menu(window: &Window, cx: &mut Context<'_, Self>) {
        let Ok(owner) = MenuOwner::of(window) else {
            return;
        };
        cx.spawn(async move |this, cx| -> Result<()> {
            let chosen = context_menu::show(owner, &menu_entries())?;
            let Some(popup) = chosen.and_then(popup_for) else {
                return Ok(());
            };
            this.update(cx, |_, cx| {
                AppState::global(cx).update(cx, |state, cx| state.show_popup(popup, cx));
            })
        })
        .detach_and_log_err(cx);
    }
}

fn on_list_event(event: &FilterListEvent, cx: &mut App) {
    match event {
        FilterListEvent::ItemClicked(key) => {
            if let Some(id) = repository_id_of_key(key) {
                AppState::global(cx).update(cx, |state, cx| {
                    state.select_repository(id, cx);
                    state.close_foldout(Foldout::Repository, cx);
                });
            }
        }
        FilterListEvent::SelectionChanged(_) => {}
    }
}

fn add_button(list: WeakEntity<RepositoryList>, tokens: &Tokens) -> AnyElement {
    let arrow = icon(octicons::TRIANGLE_DOWN, metrics::ICON_HEIGHT)
        .ml(metrics::ADD_BUTTON_ICON_MARGIN - tokens.spacing)
        .text_color(tokens.secondary_button_text_color);
    Button::new("new-repository-button", ADD_LABEL)
        .on_click(move |_event, window, cx| {
            list.update(cx, |_, cx| RepositoryList::show_add_menu(window, cx))
                .ok();
        })
        .child(arrow)
        .into_any_element()
}

impl Render for RepositoryList {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<'_, Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .size_full()
            .min_h_0()
            .child(self.filter_list.clone())
    }
}
