use desktop_kit::{Appearance, Theme};
use desktop_state::{AppState, ApplicationTheme, PreferencesTab, Settings};
use gpui_kit::Context;

fn tab(name: &str) -> Option<PreferencesTab> {
    let tab = match name {
        "preferences-accounts" => PreferencesTab::Accounts,
        "preferences-integrations" => PreferencesTab::Integrations,
        "preferences-git" => PreferencesTab::Git,
        "preferences-appearance" => PreferencesTab::Appearance,
        "preferences-notifications" => PreferencesTab::Notifications,
        "preferences-prompts" => PreferencesTab::Prompts,
        "preferences-advanced" => PreferencesTab::Advanced,
        "preferences-accessibility" => PreferencesTab::Accessibility,
        _ => return None,
    };
    Some(tab)
}

fn keep_scene_theme(cx: &mut Context<'_, AppState>) {
    let theme = match Theme::appearance(cx) {
        Appearance::Light => ApplicationTheme::Light,
        Appearance::Dark => ApplicationTheme::Dark,
    };
    let Some(settings) = Settings::try_global(cx) else {
        return;
    };
    settings.update(cx, |settings, cx| {
        let mut appearance = settings.preferences().appearance;
        appearance.theme = theme;
        settings.set_appearance(appearance, cx);
    });
}

pub(crate) fn apply(name: &str, state: &mut AppState, cx: &mut Context<'_, AppState>) -> bool {
    let Some(tab) = tab(name) else {
        return name.starts_with("preferences-");
    };
    keep_scene_theme(cx);
    state.show_preferences(tab, cx);
    true
}
