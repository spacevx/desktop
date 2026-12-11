use desktop_kit::{
    Theme,
    tokens::{form, typography, window as chrome},
};
use gpui_kit::{
    App, AppContext, Bounds, Context, IntoElement, ParentElement, Render, SharedString, Styled,
    Subscription, TitlebarOptions, Window, WindowBounds, WindowOptions, div, relative, size,
};

use crate::window::TitleBar;

struct AppWindow {
    _subscriptions: [Subscription; 2],
}

impl AppWindow {
    fn new(window: &mut Window, cx: &mut Context<'_, Self>) -> Self {
        Self {
            _subscriptions: [
                cx.observe_window_activation(window, |_, _, cx| cx.notify()),
                cx.observe_window_bounds(window, |_, _, cx| cx.notify()),
            ],
        }
    }
}

impl Render for AppWindow {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let tokens = Theme::tokens(cx);
        div()
            .flex()
            .flex_col()
            .size_full()
            .bg(tokens.background_color)
            .text_color(tokens.text_color)
            .font_family(typography::SANS_SERIF_FAMILY)
            .text_size(tokens.font_size)
            .line_height(relative(form::LINE_HEIGHT))
            .child(TitleBar)
            .child(div().flex_1())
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
