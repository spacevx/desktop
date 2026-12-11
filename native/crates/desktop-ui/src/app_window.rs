use desktop_kit::{
    Theme,
    tokens::{form, typography, window as chrome},
};
use desktop_state::{AppState, Foldout, RepositoryState};
use gpui_kit::{
    AnyElement, App, AppContext, Bounds, Context, Entity, EntityId, InteractiveElement,
    IntoElement, ModifiersChangedEvent, ParentElement, Render, SharedString, Styled, Subscription,
    TitlebarOptions, Window, WindowBounds, WindowOptions, div, prelude::FluentBuilder, relative,
    size,
};

use crate::{
    app_menu::AppMenuBar, banners::BannerArea, blank_slate::BlankSlate,
    cloning::CloningRepositoryView, popups::PopupLayer, repository::RepositoryView,
    toolbar::Toolbar, window::TitleBar,
};

struct ShownRepository {
    state: EntityId,
    view: Entity<RepositoryView>,
}

struct AppWindow {
    app_state: Entity<AppState>,
    menu_bar: Entity<AppMenuBar>,
    toolbar: Entity<Toolbar>,
    banners: Entity<BannerArea>,
    blank_slate: Entity<BlankSlate>,
    cloning: Entity<CloningRepositoryView>,
    popups: Entity<PopupLayer>,
    repository: Option<ShownRepository>,
    _subscriptions: [Subscription; 4],
}

impl AppWindow {
    fn new(window: &mut Window, cx: &mut Context<'_, Self>) -> Self {
        let app_state = AppState::global(cx);
        let mut this = Self {
            menu_bar: cx.new(|cx| AppMenuBar::new(window, cx)),
            toolbar: cx.new(|cx| Toolbar::new(window, cx)),
            banners: cx.new(BannerArea::new),
            blank_slate: cx.new(|cx| BlankSlate::new(window, cx)),
            cloning: cx.new(|cx| CloningRepositoryView::new(window, cx)),
            popups: cx.new(|cx| PopupLayer::new(window, cx)),
            repository: None,
            _subscriptions: [
                cx.observe_window_activation(window, Self::window_activation_changed),
                cx.observe_window_bounds(window, |_, _, cx| cx.notify()),
                cx.observe_window_appearance(window, |_, _, cx| crate::apply_theme(cx)),
                cx.observe_in(&app_state, window, |this, _, window, cx| {
                    this.show_selected_repository(window, cx);
                    cx.notify();
                }),
            ],
            app_state,
        };
        this.show_selected_repository(window, cx);
        this
    }

    fn window_activation_changed(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if window.is_window_active() {
            self.app_state
                .update(cx, |state, cx| state.refresh_selected_repository(cx));
        }
        cx.notify();
    }

    fn show_selected_repository(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let selected: Option<Entity<RepositoryState>> =
            self.app_state.read(cx).selected_repository().cloned();
        let shown = self.repository.as_ref().map(|shown| shown.state);
        if shown == selected.as_ref().map(Entity::entity_id) {
            return;
        }
        self.repository = selected.map(|state| ShownRepository {
            state: state.entity_id(),
            view: cx.new(|cx| RepositoryView::new(state, window, cx)),
        });
    }

    fn modifiers_changed(
        &mut self,
        event: &ModifiersChangedEvent,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.menu_bar.update(cx, |menu_bar, cx| {
            menu_bar.modifiers_changed(event, window, cx);
        });
    }

    fn is_title_bar_shown(&self, window: &Window, cx: &App) -> bool {
        !window.is_fullscreen() || self.app_state.read(cx).foldout() == Some(Foldout::AppMenu)
    }

    fn content(&self, cx: &App) -> AnyElement {
        if self.app_state.read(cx).cloning().is_some() {
            return self.cloning.clone().into_any_element();
        }
        match &self.repository {
            Some(shown) => shown.view.clone().into_any_element(),
            None => self.blank_slate.clone().into_any_element(),
        }
    }
}

impl Render for AppWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let tokens = Theme::tokens(cx);
        let is_title_bar_shown = self.is_title_bar_shown(window, cx);
        div()
            .flex()
            .flex_col()
            .size_full()
            .on_modifiers_changed(cx.listener(Self::modifiers_changed))
            .bg(tokens.background_color)
            .text_color(tokens.text_color)
            .font_family(typography::SANS_SERIF_FAMILY)
            .text_size(tokens.font_size)
            .line_height(relative(form::LINE_HEIGHT))
            .when(is_title_bar_shown, |root| {
                root.child(TitleBar::new(self.menu_bar.clone()))
            })
            .child(self.toolbar.clone())
            .child(self.banners.clone())
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .child(self.content(cx)),
            )
            .child(self.popups.clone())
    }
}

pub fn open_main_window(cx: &mut App) {
    let opened = gpui_kit::open_window(window_options(cx), cx, |window, cx| {
        cx.new(|cx| AppWindow::new(window, cx))
    });
    cx.spawn(async move |cx| {
        if let Err(error) = opened.await {
            log::error!("cannot open the main window: {error:#}");
            cx.update(|cx| cx.quit());
        }
    })
    .detach();
}

fn window_options(cx: &App) -> WindowOptions {
    let minimum_size = size(chrome::MINIMUM_WIDTH, chrome::MINIMUM_HEIGHT);
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
            None,
            minimum_size,
            cx,
        ))),
        titlebar: Some(TitlebarOptions {
            title: Some(SharedString::new_static(chrome::TITLE)),
            appears_transparent: true,
            traffic_light_position: None,
        }),
        window_min_size: Some(minimum_size),
        ..WindowOptions::default()
    }
}
