use std::{cell::Cell, process::ExitCode, rc::Rc, sync::Arc};

use desktop_install::{InstallError, PRODUCT_NAME};
use desktop_kit::{Appearance, Assets, Theme, tokens::release};
use desktop_win::message_box::{MessageKind, show_message};
use gpui_kit::{
    App, AppContext, Bounds, Context, Image, ImageFormat, InteractiveElement, IntoElement,
    ParentElement, Render, SharedString, StatefulInteractiveElement, Styled, TitlebarOptions,
    Window, WindowBounds, WindowOptions, div, img, size,
};

use crate::{arguments::SetupOptions, setup};

const SPLASH: &[u8] = include_bytes!(env!("DESKTOP_INSTALLER_SPLASH_PATH"));
const TITLE: &str = "Installing GitHub Desktop Native";

struct SplashView {
    image: Arc<Image>,
}

impl Render for SplashView {
    fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
        div()
            .id("installer-splash")
            .aria_label(TITLE)
            .size(release::INSTALLER_SPLASH_SIZE)
            .child(img(Arc::clone(&self.image)).size_full())
    }
}

fn window_options(cx: &App) -> WindowOptions {
    let splash = size(
        release::INSTALLER_SPLASH_SIZE,
        release::INSTALLER_SPLASH_SIZE,
    );
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, splash, cx))),
        titlebar: Some(TitlebarOptions {
            title: Some(SharedString::new_static(TITLE)),
            appears_transparent: true,
            traffic_light_position: None,
        }),
        is_resizable: false,
        is_minimizable: false,
        ..WindowOptions::default()
    }
}

fn open_splash(cx: &mut App) {
    let opened = gpui_kit::open_window(window_options(cx), cx, |_, cx| {
        cx.new(|_| SplashView {
            image: Arc::new(Image::from_bytes(ImageFormat::Gif, SPLASH.to_vec())),
        })
    });
    cx.spawn(async move |_| {
        if let Err(error) = opened.await {
            log::error!("cannot open the installer window: {error:#}");
        }
    })
    .detach();
}

fn finish(result: Result<(), InstallError>, exit: &Cell<ExitCode>, cx: &mut App) {
    for window in cx.windows() {
        let closed = window.update(cx, |_, window, _| window.remove_window());
        drop(closed);
    }
    if let Err(error) = result {
        show_message(PRODUCT_NAME, &error.to_string(), MessageKind::Error);
        exit.set(ExitCode::FAILURE);
    }
    cx.quit();
}

fn start(cx: &mut App) {
    gpui_kit::init(cx);
    desktop_kit::init(cx);
    Theme::install(Appearance::Light, cx);
    open_splash(cx);
}

pub fn preview() {
    gpui_kit::application().with_assets(Assets).run(|cx| {
        start(cx);
        cx.on_window_closed(|cx, _| cx.quit()).detach();
    });
}

pub(crate) fn run(options: SetupOptions) -> ExitCode {
    let exit = Rc::new(Cell::new(ExitCode::SUCCESS));
    let outcome = Rc::clone(&exit);
    gpui_kit::application().with_assets(Assets).run(move |cx| {
        start(cx);
        let work = cx.background_spawn(async move { setup::perform(options) });
        cx.spawn(async move |cx| {
            let result = work
                .await
                .and_then(|executable| setup::launch(&executable, options.launch));
            cx.update(|cx| finish(result, &outcome, cx));
        })
        .detach();
    });
    exit.get()
}
