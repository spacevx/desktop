use std::path::PathBuf;

use crate::{
    CONFIGURE_CUSTOM_EDITOR_LABEL, CustomIntegration, IntegrationPreferences, IntegrationSource,
    Shell, TARGET_PATH_ARGUMENT,
};

pub const CONFIGURE_CUSTOM_SHELL_LABEL: &str = "Configure custom shell…";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IntegrationChoice<T> {
    pub detected: Vec<T>,
    pub selected: Option<T>,
    pub source: IntegrationSource,
    pub custom: CustomIntegration,
}

fn custom_or_default(custom: Option<&CustomIntegration>) -> CustomIntegration {
    custom.cloned().unwrap_or_else(|| CustomIntegration {
        path: PathBuf::new(),
        arguments: TARGET_PATH_ARGUMENT.to_owned(),
    })
}

impl<T: Clone + PartialEq> IntegrationChoice<T> {
    fn new(
        selected: Option<T>,
        source: IntegrationSource,
        custom: Option<&CustomIntegration>,
    ) -> Self {
        Self {
            detected: Vec::new(),
            selected,
            source,
            custom: custom_or_default(custom),
        }
    }

    pub fn detect(&mut self, detected: Vec<T>) {
        let is_known = self
            .selected
            .as_ref()
            .is_some_and(|selected| detected.contains(selected));
        if !is_known && let Some(first) = detected.first() {
            self.selected = Some(first.clone());
        }
        self.detected = detected;
    }

    pub fn selected_index(&self) -> Option<usize> {
        match self.source {
            IntegrationSource::Custom => Some(self.detected.len()),
            IntegrationSource::Detected => {
                let selected = self.selected.as_ref()?;
                self.detected.iter().position(|found| found == selected)
            }
        }
    }

    pub fn select_index(&mut self, index: usize) {
        if let Some(found) = self.detected.get(index) {
            self.selected = Some(found.clone());
            self.source = IntegrationSource::Detected;
        } else {
            self.source = IntegrationSource::Custom;
        }
    }

    pub fn is_custom(&self) -> bool {
        self.source == IntegrationSource::Custom
    }
}

impl IntegrationChoice<String> {
    pub fn editor(preferences: &IntegrationPreferences, selected: Option<&str>) -> Self {
        Self::new(
            selected.map(str::to_owned),
            preferences.editor_source,
            preferences.custom_editor.as_ref(),
        )
    }

    pub fn options(&self) -> Vec<String> {
        self.detected
            .iter()
            .cloned()
            .chain(std::iter::once(CONFIGURE_CUSTOM_EDITOR_LABEL.to_owned()))
            .collect()
    }
}

impl IntegrationChoice<Shell> {
    pub fn shell(preferences: &IntegrationPreferences) -> Self {
        Self::new(
            Some(preferences.shell),
            preferences.shell_source,
            preferences.custom_shell.as_ref(),
        )
    }

    pub fn options(&self) -> Vec<String> {
        self.detected
            .iter()
            .map(|shell| shell.label().to_owned())
            .chain(std::iter::once(CONFIGURE_CUSTOM_SHELL_LABEL.to_owned()))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::IntegrationChoice;
    use crate::{CustomIntegration, IntegrationPreferences, IntegrationSource, Shell};

    #[test]
    fn selects_the_first_detected_editor_when_the_stored_one_is_missing() {
        let mut choice =
            IntegrationChoice::editor(&IntegrationPreferences::default(), Some("Atom"));
        choice.detect(vec![
            "Visual Studio Code".to_owned(),
            "Notepad++".to_owned(),
        ]);
        assert_eq!(choice.selected.as_deref(), Some("Visual Studio Code"));
        assert_eq!(choice.selected_index(), Some(0));
        assert_eq!(
            choice.options(),
            [
                "Visual Studio Code",
                "Notepad++",
                "Configure custom editor…"
            ]
        );
    }

    #[test]
    fn switches_to_the_custom_integration_after_the_detected_ones() {
        let mut choice = IntegrationChoice::shell(&IntegrationPreferences::default());
        choice.detect(vec![Shell::Cmd, Shell::GitBash]);
        choice.select_index(1);
        assert_eq!(choice.selected, Some(Shell::GitBash));
        choice.select_index(2);
        assert!(choice.is_custom());
        assert_eq!(choice.selected_index(), Some(2));
        assert_eq!(
            choice.options().last().map(String::as_str),
            Some("Configure custom shell…")
        );
    }

    #[test]
    fn keeps_the_stored_custom_integration() {
        let preferences = IntegrationPreferences {
            editor_source: IntegrationSource::Custom,
            custom_editor: Some(CustomIntegration {
                path: PathBuf::from(r"C:\editor.exe"),
                arguments: "--wait".to_owned(),
            }),
            ..IntegrationPreferences::default()
        };
        let choice = IntegrationChoice::editor(&preferences, None);
        assert!(choice.is_custom());
        assert_eq!(choice.custom.arguments, "--wait");
        assert_eq!(choice.selected_index(), Some(0));
    }
}
