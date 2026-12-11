use desktop_kit::{Appearance, Theme};
use desktop_state::{ApplicationTheme, Settings};
use gpui_kit::{App, WindowAppearance};

const fn system_appearance(appearance: WindowAppearance) -> Appearance {
    match appearance {
        WindowAppearance::Light | WindowAppearance::VibrantLight => Appearance::Light,
        WindowAppearance::Dark | WindowAppearance::VibrantDark => Appearance::Dark,
    }
}

fn resolved(theme: ApplicationTheme, cx: &App) -> Appearance {
    match theme {
        ApplicationTheme::Light => Appearance::Light,
        ApplicationTheme::Dark => Appearance::Dark,
        ApplicationTheme::System => system_appearance(cx.window_appearance()),
    }
}

pub fn apply_theme(cx: &mut App) {
    let appearance = resolved(Settings::current(cx).appearance.theme, cx);
    if Theme::appearance(cx) != appearance {
        Theme::install(appearance, cx);
    }
}

pub(crate) fn init(cx: &mut App) {
    if let Some(settings) = Settings::try_global(cx) {
        cx.observe(&settings, |_, cx| apply_theme(cx)).detach();
    }
}
