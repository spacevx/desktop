mod actions;
mod app_menu;
mod app_window;
mod blank_slate;
mod changes;
mod cloning;
mod dialogs;
mod diff;
mod history;
mod popups;
mod repository;
mod terminal;
mod toolbar;
mod window;

pub use app_window::open_main_window;

pub fn init(cx: &mut gpui_kit::App) {
    app_menu::init(cx);
    toolbar::init(cx);
    changes::init(cx);
    diff::init(cx);
    history::init(cx);
    popups::init(cx);
    terminal::init(cx);
}
