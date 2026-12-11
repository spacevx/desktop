mod ahead_behind;
mod branch_button;
mod branch_list;
mod button;
mod foldout;
mod push_pull_button;
mod repository_button;
mod repository_list;
mod row_colors;
mod worktree_button;
mod worktree_list;
mod worktree_menu;

use std::{cell::Cell, rc::Rc, time::SystemTime};

use desktop_kit::{
    Theme,
    tokens::{repository as layout, toolbar as metrics, worktrees},
};
use desktop_state::{
    AppState, BranchButtonState, Foldout, FoldoutAccess, RepositoryState, branch_button_state,
    rebasing_branch_button, relative_time,
};
use gpui_kit::{
    AnyElement, App, AppContext, Bounds, Context, Entity, FocusHandle, InteractiveElement,
    IntoElement, ParentElement, Pixels, Render, Styled, Subscription, Task, Window,
    base::ElementExt, div, px, size,
};

pub(crate) use self::row_colors::RowColors;
use self::{
    branch_button::{branch_button, branch_disclosure, open_branches_on_commit_drag},
    branch_list::BranchList,
    button::{Disclosure, ToolbarButton},
    foldout::{FoldoutLayer, FoldoutPlacement, toggle},
    push_pull_button::push_pull_button,
    repository_button::repository_button,
    repository_list::RepositoryList,
    worktree_list::WorktreeList,
};

struct ShownRepository {
    state: Entity<RepositoryState>,
    branch_list: Entity<BranchList>,
    worktree_list: Entity<WorktreeList>,
    _subscription: Subscription,
}

struct FocusHandles {
    repository_button: FocusHandle,
    branch_button: FocusHandle,
    worktree_button: FocusHandle,
    foldout: FocusHandle,
}

pub(crate) struct Toolbar {
    app_state: Entity<AppState>,
    repository_list: Entity<RepositoryList>,
    repository: Option<ShownRepository>,
    open_foldout: Option<Foldout>,
    focus: FocusHandles,
    bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    clock: Option<(Option<SystemTime>, Task<()>)>,
    _subscriptions: [Subscription; 2],
}

fn sidebar_width(window: &Window, cx: &App) -> Pixels {
    let stored = px(AppState::global(cx).read(cx).sidebar_width());
    let available = window.viewport_size().width - layout::TOOLBAR_BUTTONS_MINIMUM_WIDTH;
    let maximum = available.max(layout::SIDEBAR_MINIMUM_WIDTH);
    stored.clamp(layout::SIDEBAR_MINIMUM_WIDTH, maximum)
}

fn sized(width: Pixels, button: ToolbarButton) -> AnyElement {
    div()
        .flex()
        .flex_none()
        .w(width)
        .h_full()
        .child(button)
        .into_any_element()
}

impl Toolbar {
    pub(crate) fn new(window: &mut Window, cx: &mut Context<'_, Self>) -> Self {
        let app_state = AppState::global(cx);
        let mut toolbar = Self {
            repository_list: cx.new(|cx| RepositoryList::new(window, cx)),
            repository: None,
            open_foldout: None,
            focus: FocusHandles {
                repository_button: cx.focus_handle(),
                branch_button: cx.focus_handle(),
                worktree_button: cx.focus_handle(),
                foldout: cx.focus_handle(),
            },
            bounds: Rc::new(Cell::new(None)),
            clock: None,
            _subscriptions: [
                cx.observe_in(&app_state, window, |this, _, window, cx| {
                    this.sync(window, cx);
                    cx.notify();
                }),
                cx.observe_window_bounds(window, |_, _, cx| cx.notify()),
            ],
            app_state,
        };
        toolbar.sync(window, cx);
        toolbar
    }

    fn sync(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.show_selected_repository(window, cx);
        self.schedule_clock(cx);
        self.sync_foldout(window, cx);
    }

    fn show_selected_repository(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let selected = self.app_state.read(cx).selected_repository().cloned();
        let shown = self
            .repository
            .as_ref()
            .map(|shown| shown.state.entity_id());
        if shown == selected.as_ref().map(Entity::entity_id) {
            return;
        }
        self.repository = selected.map(|state| ShownRepository {
            branch_list: cx.new(|cx| BranchList::new(state.clone(), window, cx)),
            worktree_list: cx.new(|cx| WorktreeList::new(state.clone(), window, cx)),
            _subscription: cx.observe_in(&state, window, |this, _, window, cx| {
                this.schedule_clock(cx);
                this.sync_foldout(window, cx);
                cx.notify();
            }),
            state,
        });
    }

    fn schedule_clock(&mut self, cx: &mut Context<'_, Self>) {
        let last_fetched = self
            .repository
            .as_ref()
            .and_then(|shown| shown.state.read(cx).last_fetched());
        if matches!(&self.clock, Some((basis, _)) if *basis == last_fetched) {
            return;
        }
        self.clock = last_fetched.map(|then| {
            let delay = relative_time(then, SystemTime::now()).refresh_after;
            let task = cx.spawn(async move |this, cx| {
                cx.background_executor().timer(delay).await;
                this.update(cx, |this, cx| {
                    this.clock = None;
                    this.schedule_clock(cx);
                    cx.notify();
                })
                .ok();
            });
            (last_fetched, task)
        });
    }

    fn branch_state(&self, cx: &App) -> Option<BranchButtonState> {
        let repository = self.repository.as_ref()?.state.read(cx);
        if repository.is_missing() || self.app_state.read(cx).cloning().is_some() {
            return None;
        }
        branch_button_state(
            repository.tip(),
            repository.branches(),
            repository.checkout_progress(),
        )
        .map(|state| rebasing_branch_button(state, repository.rebase_target_branch()))
    }

    fn shown_foldout(&self, cx: &App) -> Option<Foldout> {
        match self.app_state.read(cx).foldout()? {
            Foldout::Repository => Some(Foldout::Repository),
            Foldout::Branch => {
                let state = self.branch_state(cx)?;
                match state.foldout {
                    FoldoutAccess::CanOpen => Some(Foldout::Branch),
                    FoldoutAccess::Blocked => None,
                }
            }
            Foldout::Worktree => self
                .is_worktree_button_shown(cx)
                .then_some(Foldout::Worktree),
            Foldout::AppMenu | Foldout::PushPull => None,
        }
    }

    fn sync_foldout(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let shown = self.shown_foldout(cx);
        if shown == self.open_foldout {
            return;
        }
        let closed = self.open_foldout.take();
        self.open_foldout = shown;
        if let Some(closed) = closed {
            self.foldout_closed(closed, shown, window, cx);
        }
        let lists = self
            .repository
            .as_ref()
            .map(|shown| (&shown.branch_list, &shown.worktree_list));
        match (shown, lists) {
            (Some(Foldout::Repository), _) => self.repository_list.update(cx, |list, cx| {
                list.select_current(cx);
                list.focus_filter(window, cx);
            }),
            (Some(Foldout::Branch), Some((list, _))) => list.update(cx, |list, cx| {
                list.select_current(cx);
                list.focus_filter(window, cx);
            }),
            (Some(Foldout::Worktree), Some((_, list))) => {
                list.update(cx, |list, cx| list.focus_filter(window, cx));
            }
            (
                Some(Foldout::Branch | Foldout::Worktree | Foldout::AppMenu | Foldout::PushPull)
                | None,
                _,
            ) => {}
        }
    }

    fn foldout_closed(
        &self,
        closed: Foldout,
        next: Option<Foldout>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let button = match closed {
            Foldout::Repository => &self.focus.repository_button,
            Foldout::Branch => {
                if let Some(shown) = &self.repository {
                    shown
                        .branch_list
                        .update(cx, |list, cx| list.clear_filter(window, cx));
                }
                &self.focus.branch_button
            }
            Foldout::Worktree => {
                if let Some(shown) = &self.repository {
                    let list = &shown.worktree_list;
                    list.update(cx, |list, cx| list.clear_filter(window, cx));
                }
                &self.focus.worktree_button
            }
            Foldout::AppMenu | Foldout::PushPull => return,
        };
        let has_popup = self.app_state.read(cx).current_popup().is_some();
        if next.is_none() && !has_popup && self.focus.foldout.contains_focused(window, cx) {
            window.focus(button, cx);
        }
    }

    fn disclosure(&self, foldout: Foldout) -> Disclosure {
        if self.open_foldout == Some(foldout) {
            Disclosure::Open
        } else {
            Disclosure::Closed
        }
    }

    fn branch_button(&self, cx: &App) -> Option<AnyElement> {
        let state = self.branch_state(cx)?;
        let is_open = self.open_foldout == Some(Foldout::Branch);
        let disclosure = branch_disclosure(&state, is_open);
        let button = branch_button(state, disclosure).track_focus(&self.focus.branch_button);
        let button = match disclosure {
            Disclosure::Hidden => button,
            Disclosure::Closed | Disclosure::Open => {
                button.on_click(|_event, _window, cx| toggle(Foldout::Branch, cx))
            }
        };
        Some(open_branches_on_commit_drag(sized(
            metrics::BRANCH_BUTTON_WIDTH,
            button,
        )))
    }

    fn push_pull_button(&self, cx: &App) -> Option<AnyElement> {
        let shown = self.repository.as_ref()?;
        let repository = shown.state.read(cx);
        let is_hidden = repository.is_missing()
            || !repository.has_loaded()
            || self.app_state.read(cx).cloning().is_some();
        if is_hidden {
            return None;
        }
        let button = push_pull_button(&shown.state, cx);
        Some(sized(metrics::PUSH_PULL_BUTTON_WIDTH, button))
    }

    fn placement(&self, foldout: Foldout, window: &Window, cx: &App) -> FoldoutPlacement {
        let tokens = Theme::tokens(cx);
        let viewport = window.viewport_size();
        let toolbar_top = self
            .bounds
            .get()
            .map_or(tokens.win32_title_bar_height, |bounds| bounds.origin.y);
        let height = viewport.height - toolbar_top - tokens.toolbar_height;
        let sidebar = sidebar_width(window, cx);
        let (left, width) = match foldout {
            Foldout::Repository | Foldout::AppMenu | Foldout::PushPull => (px(0.0), sidebar),
            Foldout::Branch => (
                sidebar + self.worktree_button_width(cx),
                metrics::BRANCH_BUTTON_WIDTH.max(metrics::BRANCH_FOLDOUT_MINIMUM_WIDTH),
            ),
            Foldout::Worktree => (
                sidebar,
                worktrees::WORKTREE_BUTTON_WIDTH.max(worktrees::WORKTREE_FOLDOUT_MINIMUM_WIDTH),
            ),
        };
        FoldoutPlacement {
            top: tokens.toolbar_height,
            left,
            width,
            container: size(viewport.width, height.max(px(0.0))),
        }
    }

    fn foldout_layer(&self, window: &Window, cx: &App) -> Option<FoldoutLayer> {
        let foldout = self.open_foldout?;
        let content = match foldout {
            Foldout::Repository => self.repository_list.clone().into_any_element(),
            Foldout::Branch => self
                .repository
                .as_ref()?
                .branch_list
                .clone()
                .into_any_element(),
            Foldout::Worktree => self
                .repository
                .as_ref()?
                .worktree_list
                .clone()
                .into_any_element(),
            Foldout::AppMenu | Foldout::PushPull => return None,
        };
        let placement = self.placement(foldout, window, cx);
        Some(FoldoutLayer::new(
            foldout,
            placement,
            &self.focus.foldout,
            content,
        ))
    }

    fn track_bounds(
        &self,
        cx: &Context<'_, Self>,
    ) -> impl FnOnce(Bounds<Pixels>, &mut Window, &mut App) + use<> {
        let measured = Rc::clone(&self.bounds);
        let toolbar = cx.entity().downgrade();
        move |bounds, window, _cx| {
            if measured.replace(Some(bounds)) != Some(bounds) {
                window.on_next_frame(move |_window, cx| {
                    toolbar.update(cx, |_, cx| cx.notify()).ok();
                });
            }
        }
    }
}

impl Render for Toolbar {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let tokens = Theme::tokens(cx);
        let state = self.app_state.read(cx);
        if state.repositories().is_empty() && state.cloning().is_none() {
            return div().into_any_element();
        }
        let repository = repository_button(state, self.disclosure(Foldout::Repository), cx)
            .track_focus(&self.focus.repository_button)
            .on_click(|_event, _window, cx| toggle(Foldout::Repository, cx));
        div()
            .id("desktop-app-toolbar")
            .relative()
            .flex()
            .flex_row()
            .flex_none()
            .w_full()
            .min_w_0()
            .h(tokens.toolbar_height)
            .bg(tokens.toolbar_background_color)
            .text_color(tokens.toolbar_text_color)
            .border_b(metrics::BUTTON_BORDER_WIDTH)
            .border_color(tokens.toolbar_border_color)
            .on_prepaint(self.track_bounds(cx))
            .child(sized(sidebar_width(window, cx), repository))
            .children(self.worktree_button(cx))
            .children(self.branch_button(cx))
            .children(self.push_pull_button(cx))
            .children(self.foldout_layer(window, cx))
            .into_any_element()
    }
}

pub(crate) const fn init(_cx: &mut App) {}
