mod accelerator;
mod availability;
mod commands;
mod definition;
mod events;
mod labels;
mod model;
mod navigation;
mod render;

use desktop_state::{AppState, Foldout, Integrations};
use gpui_kit::{
    AnyWindowHandle, App, Context, Entity, EntityId, FocusHandle, Subscription, Window,
};

use crate::actions::Command;
use availability::MenuContext;
use model::{Menu, build_menus};
use navigation::Navigation;

struct FollowedRepository {
    id: EntityId,
    _subscription: Subscription,
}

pub(crate) struct AppMenuBar {
    app_state: Entity<AppState>,
    window: AnyWindowHandle,
    focus_handle: FocusHandle,
    menus: Vec<Menu>,
    navigation: Navigation,
    stolen_focus: Option<FocusHandle>,
    text_commands: Vec<Command>,
    followed_repository: Option<FollowedRepository>,
    _subscriptions: [Subscription; 5],
}

impl AppMenuBar {
    pub(crate) fn new(window: &mut Window, cx: &mut Context<'_, Self>) -> Self {
        let app_state = AppState::global(cx);
        let focus_handle = cx.focus_handle();
        let weak = cx.weak_entity();
        let mut this = Self {
            window: window.window_handle(),
            menus: Vec::new(),
            navigation: Navigation::default(),
            stolen_focus: None,
            text_commands: Vec::new(),
            followed_repository: None,
            _subscriptions: [
                cx.observe_in(&app_state, window, |this, _, window, cx| {
                    this.app_state_changed(window, cx);
                }),
                cx.observe(&Integrations::global(cx), |this, _, cx| {
                    this.rebuild_menus(cx);
                }),
                cx.observe_window_activation(window, Self::window_activation_changed),
                cx.on_focus_out(&focus_handle, window, |this, _, window, cx| {
                    this.focus_left(window, cx);
                }),
                cx.intercept_keystrokes(move |event, window, cx| {
                    weak.update(cx, |this, cx| this.keystroke_intercepted(event, window, cx))
                        .ok();
                }),
            ],
            app_state,
            focus_handle,
        };
        this.app_state_changed(window, cx);
        this
    }

    fn has_popup(&self, cx: &App) -> bool {
        self.app_state.read(cx).current_popup().is_some()
    }

    fn rebuild_menus(&mut self, cx: &mut Context<'_, Self>) {
        self.menus = build_menus(&MenuContext::read(&self.text_commands, cx));
        cx.notify();
    }

    fn follow_selected_repository(&mut self, cx: &mut Context<'_, Self>) {
        let selected = self.app_state.read(cx).selected_repository().cloned();
        let followed = self
            .followed_repository
            .as_ref()
            .map(|followed| followed.id);
        if followed == selected.as_ref().map(Entity::entity_id) {
            return;
        }
        self.followed_repository = selected.map(|repository| FollowedRepository {
            id: repository.entity_id(),
            _subscription: cx.observe(&repository, |this, _, cx| this.rebuild_menus(cx)),
        });
    }

    fn app_state_changed(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.follow_selected_repository(cx);
        self.rebuild_menus(cx);
        let is_shown = self.app_state.read(cx).foldout() == Some(Foldout::AppMenu);
        if is_shown && !self.navigation.is_active() {
            self.capture_focus(window, cx);
            self.navigation.activate_from_keyboard();
        } else if !is_shown && self.navigation.is_active() {
            self.navigation.deactivate();
        }
        self.synchronize(window, cx);
    }

    fn capture_focus_when_inactive(&mut self, window: &Window, cx: &mut Context<'_, Self>) {
        if !self.navigation.is_active() {
            self.capture_focus(window, cx);
        }
    }

    fn capture_focus(&mut self, window: &Window, cx: &mut Context<'_, Self>) {
        let focused = window
            .focused(cx)
            .filter(|focused| *focused != self.focus_handle);
        self.text_commands = focused.as_ref().map_or_else(Vec::new, |focused| {
            Command::FORWARDED
                .iter()
                .copied()
                .filter(|command| {
                    window.is_action_available_in(command.action().as_ref(), focused, cx)
                })
                .collect()
        });
        self.stolen_focus = focused;
        self.rebuild_menus(cx);
    }

    fn synchronize(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let is_shown = self.app_state.read(cx).foldout() == Some(Foldout::AppMenu);
        let has_focus = self.focus_handle.is_focused(window);
        if self.navigation.is_active() {
            if !has_focus {
                window.focus(&self.focus_handle, cx);
            }
            if !is_shown {
                self.app_state
                    .update(cx, |state, cx| state.show_foldout(Foldout::AppMenu, cx));
            }
        } else {
            let stolen_focus = self.stolen_focus.take();
            if has_focus {
                match stolen_focus {
                    Some(previous) => window.focus(&previous, cx),
                    None => window.blur(cx),
                }
            }
            if is_shown {
                self.app_state
                    .update(cx, |state, cx| state.close_foldout(Foldout::AppMenu, cx));
            }
        }
        cx.notify();
    }

    fn execute(command: Command, window: &mut Window, cx: &mut Context<'_, Self>) {
        window.dispatch_action(command.action(), cx);
    }
}

pub(crate) fn init(cx: &mut App) {
    commands::init(cx);
}
