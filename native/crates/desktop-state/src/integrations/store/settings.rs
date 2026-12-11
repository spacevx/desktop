use gpui_kit::{AppContext, Context};

use super::Integrations;
use crate::{
    Shell, StateError, Storage,
    integrations::{
        CustomIntegration, IntegrationSource,
        preferences::{self, IntegrationKind},
    },
};

fn persist(
    storage: Storage,
    work: impl FnOnce(&Storage) -> Result<(), StateError> + Send + 'static,
    cx: &Context<'_, Integrations>,
) {
    cx.background_spawn(async move {
        if let Err(error) = work(&storage) {
            log::error!("Could not save the integration preferences: {error}");
        }
    })
    .detach();
}

impl Integrations {
    pub fn set_selected_editor(&mut self, editor: String, cx: &mut Context<'_, Self>) {
        self.remember_editor(editor.clone(), cx);
        self.selected_editor = Some(editor);
        let detection = self.detected_editors(cx);
        cx.spawn(async move |this, cx| {
            let editors = detection.await;
            this.update(cx, |this, cx| this.resolve_editor(&editors, cx))
                .ok();
        })
        .detach();
    }

    pub fn set_shell(&mut self, shell: Shell, cx: &mut Context<'_, Self>) {
        self.preferences.shell = shell;
        persist(
            self.services.storage.clone(),
            move |storage| preferences::save_shell(storage, shell),
            cx,
        );
        cx.notify();
    }

    pub fn set_editor_source(&mut self, source: IntegrationSource, cx: &mut Context<'_, Self>) {
        self.preferences.editor_source = source;
        self.save_source(IntegrationKind::Editor, source, cx);
    }

    pub fn set_shell_source(&mut self, source: IntegrationSource, cx: &mut Context<'_, Self>) {
        self.preferences.shell_source = source;
        self.save_source(IntegrationKind::Shell, source, cx);
    }

    pub fn set_custom_editor(&mut self, custom: CustomIntegration, cx: &mut Context<'_, Self>) {
        self.preferences.custom_editor = Some(custom.clone());
        self.save_custom(IntegrationKind::Editor, custom, cx);
    }

    pub fn set_custom_shell(&mut self, custom: CustomIntegration, cx: &mut Context<'_, Self>) {
        self.preferences.custom_shell = Some(custom.clone());
        self.save_custom(IntegrationKind::Shell, custom, cx);
    }

    fn save_source(
        &self,
        kind: IntegrationKind,
        source: IntegrationSource,
        cx: &mut Context<'_, Self>,
    ) {
        persist(
            self.services.storage.clone(),
            move |storage| preferences::save_source(storage, kind, source),
            cx,
        );
        cx.notify();
    }

    fn save_custom(
        &self,
        kind: IntegrationKind,
        custom: CustomIntegration,
        cx: &mut Context<'_, Self>,
    ) {
        persist(
            self.services.storage.clone(),
            move |storage| preferences::save_custom(storage, kind, &custom),
            cx,
        );
        cx.notify();
    }
}
