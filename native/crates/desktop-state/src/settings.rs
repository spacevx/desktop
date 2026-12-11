mod formats;
mod git_config;
mod integration_draft;
mod model;
mod stored;
#[cfg(test)]
mod tests;

use desktop_git::HookEnvironmentOptions;
use gpui_kit::{App, AppContext, Context, Entity, Global};

pub use self::{
    formats::{
        DATE_FORMATS, DEFAULT_DATE_FORMAT, DEFAULT_NUMBER_FORMAT, DEFAULT_TIME_FORMAT,
        FormatOption, NUMBER_FORMATS, NumberFormat, TIME_FORMATS,
    },
    git_config::{
        GitPreferences, GitPreferencesError, INVALID_GIT_AUTHOR_NAME_MESSAGE, author_name_problem,
        config_lock_file_path, is_valid_git_author_name, load_git_preferences,
        save_git_preferences,
    },
    integration_draft::{CONFIGURE_CUSTOM_SHELL_LABEL, IntegrationChoice},
    model::{
        AccessibilityPreferences, AdvancedPreferences, AppearancePreferences, ApplicationTheme,
        DEFAULT_TAB_SIZE, FormattingPreferences, GitTab, HookPreferences, HookShell, Preferences,
        PreferencesTab, PromptPreferences, TAB_SIZES,
    },
};
use crate::{Services, StateError};

pub struct Settings {
    services: Services,
    preferences: Preferences,
}

struct GlobalSettings(Entity<Settings>);

impl Global for GlobalSettings {}

const fn hook_options(hooks: HookPreferences) -> HookEnvironmentOptions {
    HookEnvironmentOptions {
        is_enabled: hooks.is_enabled,
        is_cached: hooks.is_cached,
    }
}

impl Settings {
    pub fn install(cx: &mut App) -> Entity<Self> {
        let services = Services::get(cx);
        let preferences = services.storage.run(stored::load).unwrap_or_else(|error| {
            log::error!("Could not read the preferences: {error}");
            Preferences::default()
        });
        let settings = cx.new(|_| {
            let settings = Self {
                services,
                preferences,
            };
            settings.apply_hook_options();
            settings
        });
        cx.set_global(GlobalSettings(settings.clone()));
        settings
    }

    pub fn global(cx: &App) -> Entity<Self> {
        cx.global::<GlobalSettings>().0.clone()
    }

    pub fn try_global(cx: &App) -> Option<Entity<Self>> {
        cx.try_global::<GlobalSettings>()
            .map(|global| global.0.clone())
    }

    pub fn current(cx: &App) -> Preferences {
        Self::try_global(cx).map_or_else(Preferences::default, |settings| {
            *settings.read(cx).preferences()
        })
    }

    pub const fn preferences(&self) -> &Preferences {
        &self.preferences
    }

    pub fn set_appearance(
        &mut self,
        appearance: AppearancePreferences,
        cx: &mut Context<'_, Self>,
    ) {
        if self.preferences.appearance == appearance {
            return;
        }
        self.preferences.appearance = appearance;
        self.persist(cx, move |storage| {
            storage.run(|database| stored::save_appearance(database, appearance))
        });
        cx.notify();
    }

    pub fn save(&mut self, next: Preferences, cx: &mut Context<'_, Self>) {
        if self.preferences == next {
            return;
        }
        let previous = std::mem::replace(&mut self.preferences, next);
        self.apply_hook_options();
        self.persist(cx, move |storage| {
            storage.run(|database| stored::save(database, &previous, &next))
        });
        cx.notify();
    }

    fn apply_hook_options(&self) {
        if let Some(interception) = self.services.git.hook_interception() {
            interception.set_options(hook_options(self.preferences.hooks));
        }
    }

    fn persist(
        &self,
        cx: &Context<'_, Self>,
        operation: impl FnOnce(&crate::Storage) -> Result<(), StateError> + Send + 'static,
    ) {
        let storage = self.services.storage.clone();
        cx.background_spawn(async move {
            if let Err(error) = operation(&storage) {
                log::error!("Could not save the preferences: {error}");
            }
        })
        .detach();
    }
}
