use std::path::PathBuf;

use gpui_kit::{AppContext, Context, Task};

use super::{Integrations, report_error, show_popup};
use crate::integrations::{
    CustomIntegration, IntegrationPopup, IntegrationSource,
    editors::find_editor_or_default,
    error::{EditorError, ShellError},
    opening::{
        git_on_path, launch_custom_editor, launch_custom_shell, launch_editor, launch_shell,
    },
    shells::find_shell_or_default,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EditorChoice {
    Detected(String),
    Custom(CustomIntegration),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GitWarning {
    Check,
    Ignore,
}

fn finish_editor(launch: Task<Result<(), EditorError>>, cx: &Context<'_, Integrations>) {
    cx.spawn(async move |_, cx| {
        if let Err(error) = launch.await {
            cx.update(|cx| show_popup(IntegrationPopup::of_editor_error(&error), cx));
        }
    })
    .detach();
}

fn finish_shell(launch: Task<Result<(), ShellError>>, cx: &Context<'_, Integrations>) {
    cx.spawn(async move |_, cx| {
        let Err(error) = launch.await else {
            return;
        };
        cx.update(|cx| match error {
            ShellError::LaunchFailed(message) => report_error(message, cx),
            ShellError::ExecutableMissing { .. } | ShellError::CustomExecutableMissing(_) => {
                show_popup(IntegrationPopup::of_shell_error(&error), cx);
            }
        });
    })
    .detach();
}

impl Integrations {
    fn custom_editor_in_use(&self) -> Option<CustomIntegration> {
        match self.preferences.editor_source {
            IntegrationSource::Custom => self.preferences.custom_editor.clone(),
            IntegrationSource::Detected => None,
        }
    }

    fn custom_shell_in_use(&self) -> Option<CustomIntegration> {
        match self.preferences.shell_source {
            IntegrationSource::Custom => self.preferences.custom_shell.clone(),
            IntegrationSource::Detected => None,
        }
    }

    fn launch_custom_editor(custom: CustomIntegration, target: PathBuf, cx: &Context<'_, Self>) {
        let launch = cx.background_spawn(async move { launch_custom_editor(&custom, &target) });
        finish_editor(launch, cx);
    }

    fn launch_detected_editor(
        &self,
        name: Option<String>,
        target: PathBuf,
        cx: &mut Context<'_, Self>,
    ) {
        let detection = self.detected_editors(cx);
        cx.spawn(async move |_, cx| {
            let editors = detection.await;
            let found = match find_editor_or_default(&editors, name.as_deref()) {
                Ok(Some(found)) => found.clone(),
                Ok(None) => {
                    let error = IntegrationPopup::of_editor_error(&EditorError::NoEditorsInstalled);
                    cx.update(|cx| show_popup(error, cx));
                    return;
                }
                Err(error) => {
                    cx.update(|cx| show_popup(IntegrationPopup::of_editor_error(&error), cx));
                    return;
                }
            };
            let launch = cx.background_spawn(async move { launch_editor(&found, &target) });
            if let Err(error) = launch.await {
                cx.update(|cx| show_popup(IntegrationPopup::of_editor_error(&error), cx));
            }
        })
        .detach();
    }

    pub fn open_in_external_editor(&mut self, target: PathBuf, cx: &mut Context<'_, Self>) {
        match self.custom_editor_in_use() {
            Some(custom) => Self::launch_custom_editor(custom, target, cx),
            None => self.launch_detected_editor(self.selected_editor.clone(), target, cx),
        }
    }

    pub fn open_with_editor(
        &mut self,
        target: PathBuf,
        choice: EditorChoice,
        cx: &mut Context<'_, Self>,
    ) {
        match choice {
            EditorChoice::Custom(custom) if !custom.path.as_os_str().is_empty() => {
                Self::launch_custom_editor(custom, target, cx);
            }
            EditorChoice::Custom(_) => {}
            EditorChoice::Detected(name) => self.launch_detected_editor(Some(name), target, cx),
        }
    }

    pub fn open_in_shell(
        &mut self,
        path: PathBuf,
        warning: GitWarning,
        cx: &mut Context<'_, Self>,
    ) {
        let check = match warning {
            GitWarning::Check => Some(cx.background_spawn(async { git_on_path().is_some() })),
            GitWarning::Ignore => None,
        };
        cx.spawn(async move |this, cx| {
            if let Some(check) = check
                && !check.await
            {
                let popup = IntegrationPopup::InstallGit { path };
                cx.update(|cx| show_popup(popup, cx));
                return;
            }
            this.update(cx, |this, cx| this.launch_shell(path, cx)).ok();
        })
        .detach();
    }

    fn launch_shell(&self, path: PathBuf, cx: &mut Context<'_, Self>) {
        if let Some(custom) = self.custom_shell_in_use() {
            let launch = cx.background_spawn(async move { launch_custom_shell(&custom, &path) });
            finish_shell(launch, cx);
            return;
        }
        let shell = self.preferences.shell;
        let detection = self.detected_shells(cx);
        cx.spawn(async move |_, cx| {
            let shells = detection.await;
            let Some(found) = find_shell_or_default(&shells, shell).cloned() else {
                return;
            };
            let launch = cx.background_spawn(async move { launch_shell(&found, &path) });
            cx.update(|cx| {
                if let Some(integrations) = Integrations::try_global(cx) {
                    integrations.update(cx, |_, cx| finish_shell(launch, cx));
                }
            });
        })
        .detach();
    }
}
