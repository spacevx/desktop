use desktop_storage::{Database, StorageError, preferences};
use serde_json::Value;

use super::{
    Shell,
    custom::{CustomIntegration, StoredFormat},
};
use crate::{StateError, Storage};

const EXTERNAL_EDITOR_KEY: &str = "externalEditor";
const SHELL_KEY: &str = "shell";
const USE_CUSTOM_EDITOR_KEY: &str = "use-custom-editor";
const CUSTOM_EDITOR_KEY: &str = "custom-editor";
const USE_CUSTOM_SHELL_KEY: &str = "use-custom-shell";
const CUSTOM_SHELL_KEY: &str = "custom-shell";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum IntegrationSource {
    #[default]
    Detected,
    Custom,
}

impl IntegrationSource {
    const fn of_custom(is_custom: bool) -> Self {
        if is_custom {
            Self::Custom
        } else {
            Self::Detected
        }
    }

    const fn is_custom(self) -> bool {
        match self {
            Self::Detected => false,
            Self::Custom => true,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct IntegrationPreferences {
    pub stored_editor: Option<String>,
    pub shell: Shell,
    pub editor_source: IntegrationSource,
    pub custom_editor: Option<CustomIntegration>,
    pub shell_source: IntegrationSource,
    pub custom_shell: Option<CustomIntegration>,
}

fn custom_integration(
    database: &Database,
    key: &str,
) -> Result<Option<CustomIntegration>, StorageError> {
    let Some(stored) = preferences::get_object::<Value>(database, key)? else {
        return Ok(None);
    };
    let Some((integration, format)) = CustomIntegration::from_stored(&stored) else {
        return Ok(None);
    };
    if format == StoredFormat::Legacy {
        preferences::set_object(database, key, &integration.to_stored())?;
    }
    Ok(Some(integration))
}

pub(crate) fn load(storage: &Storage) -> Result<IntegrationPreferences, StateError> {
    storage.run(|database| {
        let stored_shell = preferences::get_string(database, SHELL_KEY)?;
        Ok(IntegrationPreferences {
            stored_editor: preferences::get_string(database, EXTERNAL_EDITOR_KEY)?,
            shell: stored_shell
                .filter(|label| !label.is_empty())
                .map_or_else(Shell::default, |label| Shell::parse(&label)),
            editor_source: IntegrationSource::of_custom(
                preferences::get_boolean(database, USE_CUSTOM_EDITOR_KEY)?.unwrap_or_default(),
            ),
            custom_editor: custom_integration(database, CUSTOM_EDITOR_KEY)?,
            shell_source: IntegrationSource::of_custom(
                preferences::get_boolean(database, USE_CUSTOM_SHELL_KEY)?.unwrap_or_default(),
            ),
            custom_shell: custom_integration(database, CUSTOM_SHELL_KEY)?,
        })
    })
}

pub(crate) fn save_editor(storage: &Storage, editor: &str) -> Result<(), StateError> {
    storage.run(|database| preferences::set_string(database, EXTERNAL_EDITOR_KEY, editor))
}

pub(crate) fn save_shell(storage: &Storage, shell: Shell) -> Result<(), StateError> {
    storage.run(|database| preferences::set_string(database, SHELL_KEY, shell.label()))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum IntegrationKind {
    Editor,
    Shell,
}

impl IntegrationKind {
    const fn keys(self) -> (&'static str, &'static str) {
        match self {
            Self::Editor => (USE_CUSTOM_EDITOR_KEY, CUSTOM_EDITOR_KEY),
            Self::Shell => (USE_CUSTOM_SHELL_KEY, CUSTOM_SHELL_KEY),
        }
    }
}

pub(crate) fn save_source(
    storage: &Storage,
    kind: IntegrationKind,
    source: IntegrationSource,
) -> Result<(), StateError> {
    let (source_key, _) = kind.keys();
    storage.run(|database| preferences::set_boolean(database, source_key, source.is_custom()))
}

pub(crate) fn save_custom(
    storage: &Storage,
    kind: IntegrationKind,
    integration: &CustomIntegration,
) -> Result<(), StateError> {
    let (_, custom_key) = kind.keys();
    storage.run(|database| preferences::set_object(database, custom_key, &integration.to_stored()))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use desktop_storage::{Database, preferences};
    use serde_json::json;

    use super::{
        IntegrationKind, IntegrationPreferences, IntegrationSource, load, save_custom, save_editor,
        save_shell, save_source,
    };
    use crate::{Shell, Storage, integrations::custom::CustomIntegration};

    fn storage() -> Storage {
        Storage::new(Database::open_in_memory().unwrap())
    }

    #[test]
    fn defaults_to_detected_integrations_and_the_command_prompt() {
        assert_eq!(load(&storage()).unwrap(), IntegrationPreferences::default());
    }

    #[test]
    fn round_trips_every_preference_under_the_desktop_keys() {
        let storage = storage();
        let custom = CustomIntegration {
            path: PathBuf::from(r"C:\e.exe"),
            arguments: "%TARGET_PATH%".to_owned(),
        };
        save_editor(&storage, "Zed").unwrap();
        save_shell(&storage, Shell::GitBash).unwrap();
        save_source(&storage, IntegrationKind::Editor, IntegrationSource::Custom).unwrap();
        save_custom(&storage, IntegrationKind::Shell, &custom).unwrap();
        let loaded = load(&storage).unwrap();
        assert_eq!(loaded.stored_editor.as_deref(), Some("Zed"));
        assert_eq!(loaded.shell, Shell::GitBash);
        assert_eq!(loaded.editor_source, IntegrationSource::Custom);
        assert_eq!(loaded.shell_source, IntegrationSource::Detected);
        assert_eq!(loaded.custom_shell, Some(custom));
        let shell = storage
            .run(|database| preferences::get_string(database, "shell"))
            .unwrap();
        assert_eq!(shell.as_deref(), Some("Git Bash"));
    }

    #[test]
    fn migrates_legacy_custom_integrations() {
        let storage = storage();
        storage
            .run(|database| {
                preferences::set_object(
                    database,
                    "custom-editor",
                    &json!({ "path": r"C:\e.exe", "arguments": ["-n", "%TARGET_PATH%"] }),
                )
            })
            .unwrap();
        let loaded = load(&storage).unwrap();
        assert_eq!(
            loaded.custom_editor.map(|editor| editor.arguments),
            Some("-n %TARGET_PATH%".to_owned())
        );
        let stored = storage
            .run(|database| preferences::get_object::<serde_json::Value>(database, "custom-editor"))
            .unwrap();
        assert_eq!(
            stored,
            Some(json!({ "path": r"C:\e.exe", "arguments": "-n %TARGET_PATH%" }))
        );
    }
}
