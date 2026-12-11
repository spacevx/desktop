#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use desktop_kit::{Appearance, Assets, Theme};

fn main() {
    gpui_kit::application().with_assets(Assets).run(|cx| {
        gpui_kit::init(cx);
        desktop_kit::init(cx);
        Theme::install(Appearance::Light, cx);
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        desktop_ui::open_main_window(cx);
    });
}
