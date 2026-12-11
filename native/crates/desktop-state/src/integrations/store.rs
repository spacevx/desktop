mod actions;
mod settings;

use std::sync::Arc;

pub use self::actions::{EditorChoice, GitWarning};

use gpui_kit::{App, AppContext, Context, Entity, Global, Task};

use super::{
    FoundEditor, FoundShell, IntegrationPopup, IntegrationPreferences, IntegrationSource,
    editors::{detect_editors, find_editor_or_default, selected_editor_after_detection},
    preferences,
    probe::SystemProbe,
    shells::{WslDetection, detect_shells},
};
use crate::{AppState, Popup, Services, StateError};

pub struct Integrations {
    services: Services,
    preferences: IntegrationPreferences,
    selected_editor: Option<String>,
    resolved_editor: Option<String>,
    editors: Option<Arc<[FoundEditor]>>,
    shells: Option<Arc<[FoundShell]>>,
}

struct GlobalIntegrations(Entity<Integrations>);

impl Global for GlobalIntegrations {}

fn show_popup(popup: IntegrationPopup, cx: &mut App) {
    AppState::global(cx).update(cx, |state, cx| {
        state.show_popup(Popup::Integration(Box::new(popup)), cx);
    });
}

fn report_error(message: String, cx: &mut App) {
    AppState::global(cx).update(cx, |state, cx| {
        state.report_error(StateError::Message(message), cx);
    });
}

impl Integrations {
    pub fn install(cx: &mut App) -> Entity<Self> {
        let services = Services::get(cx);
        let preferences = preferences::load(&services.storage).unwrap_or_else(|error| {
            log::error!("Could not read the integration preferences: {error}");
            IntegrationPreferences::default()
        });
        let integrations = cx.new(|cx| {
            let integrations = Self {
                services,
                preferences,
                selected_editor: None,
                resolved_editor: None,
                editors: None,
                shells: None,
            };
            integrations.select_detected_editor(cx);
            integrations
        });
        cx.set_global(GlobalIntegrations(integrations.clone()));
        integrations
    }

    pub fn global(cx: &App) -> Entity<Self> {
        cx.global::<GlobalIntegrations>().0.clone()
    }

    pub fn try_global(cx: &App) -> Option<Entity<Self>> {
        cx.try_global::<GlobalIntegrations>()
            .map(|global| global.0.clone())
    }

    pub const fn preferences(&self) -> &IntegrationPreferences {
        &self.preferences
    }

    pub fn selected_editor(&self) -> Option<&str> {
        self.selected_editor.as_deref()
    }

    pub fn editor_label(&self) -> Option<&str> {
        match self.preferences.editor_source {
            IntegrationSource::Detected => self.selected_editor(),
            IntegrationSource::Custom => None,
        }
    }

    pub const fn shell_label(&self) -> Option<&'static str> {
        match self.preferences.shell_source {
            IntegrationSource::Detected => Some(self.preferences.shell.label()),
            IntegrationSource::Custom => None,
        }
    }

    pub const fn is_external_editor_available(&self) -> bool {
        match self.preferences.editor_source {
            IntegrationSource::Detected => self.selected_editor.is_some(),
            IntegrationSource::Custom => true,
        }
    }

    pub fn resolved_editor(&self) -> Option<&str> {
        self.resolved_editor.as_deref()
    }

    pub fn detected_editors(&self, cx: &mut Context<'_, Self>) -> Task<Arc<[FoundEditor]>> {
        if let Some(editors) = &self.editors {
            return Task::ready(Arc::clone(editors));
        }
        let detection = cx.background_spawn(async { Arc::from(detect_editors(&SystemProbe)) });
        cx.spawn(async move |this, cx| {
            let editors: Arc<[FoundEditor]> = detection.await;
            this.update(cx, |this, _| {
                if !editors.is_empty() {
                    this.editors = Some(Arc::clone(&editors));
                }
            })
            .ok();
            editors
        })
    }

    pub fn detected_shells(&self, cx: &mut Context<'_, Self>) -> Task<Arc<[FoundShell]>> {
        if let Some(shells) = &self.shells {
            return Task::ready(Arc::clone(shells));
        }
        let wsl = WslDetection::of_environment();
        let detection =
            cx.background_spawn(async move { Arc::from(detect_shells(&SystemProbe, wsl)) });
        cx.spawn(async move |this, cx| {
            let shells: Arc<[FoundShell]> = detection.await;
            this.update(cx, |this, _| this.shells = Some(Arc::clone(&shells)))
                .ok();
            shells
        })
    }

    fn select_detected_editor(&self, cx: &mut Context<'_, Self>) {
        let detection = self.detected_editors(cx);
        cx.spawn(async move |this, cx| {
            let editors = detection.await;
            this.update(cx, |this, cx| {
                let selected = selected_editor_after_detection(
                    &editors,
                    this.preferences.stored_editor.as_deref(),
                );
                if selected.should_remember
                    && let Some(name) = selected.name.clone()
                {
                    this.remember_editor(name, cx);
                }
                this.selected_editor = selected.name;
                this.resolve_editor(&editors, cx);
            })
            .ok();
        })
        .detach();
    }

    fn resolve_editor(&mut self, editors: &[FoundEditor], cx: &mut Context<'_, Self>) {
        let resolved = find_editor_or_default(editors, self.selected_editor.as_deref())
            .ok()
            .flatten()
            .map(|found| found.editor.clone());
        if self.resolved_editor != resolved {
            self.resolved_editor = resolved;
        }
        cx.notify();
    }

    fn remember_editor(&mut self, name: String, cx: &Context<'_, Self>) {
        self.preferences.stored_editor = Some(name.clone());
        let storage = self.services.storage.clone();
        cx.background_spawn(async move {
            if let Err(error) = preferences::save_editor(&storage, &name) {
                log::error!("Could not save the external editor: {error}");
            }
        })
        .detach();
    }
}
