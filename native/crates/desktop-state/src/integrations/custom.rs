use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use super::arguments::{
    TARGET_PATH_ARGUMENT, expand_target_path_argument, has_target_path_argument,
    parse_command_line_arguments,
};

pub const WINDOWS_EXECUTABLE_EXTENSIONS: [&str; 2] = ["exe", "com"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CustomIntegration {
    pub path: PathBuf,
    pub arguments: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StoredFormat {
    Current,
    Legacy,
}

impl CustomIntegration {
    pub fn with_default_arguments(path: PathBuf) -> Self {
        Self {
            path,
            arguments: TARGET_PATH_ARGUMENT.to_owned(),
        }
    }

    pub fn from_stored(value: &Value) -> Option<(Self, StoredFormat)> {
        let object = value.as_object()?;
        let path = object.get("path")?.as_str()?;
        let (arguments, format) = match object.get("arguments")? {
            Value::String(arguments) => (arguments.clone(), StoredFormat::Current),
            Value::Array(items) => (
                items
                    .iter()
                    .map(|item| {
                        item.as_str()
                            .map_or_else(|| item.to_string(), str::to_owned)
                    })
                    .collect::<Vec<_>>()
                    .join(" "),
                StoredFormat::Legacy,
            ),
            Value::Null | Value::Bool(_) | Value::Number(_) | Value::Object(_) => return None,
        };
        Some((
            Self {
                path: PathBuf::from(path),
                arguments,
            },
            format,
        ))
    }

    pub fn to_stored(&self) -> Value {
        let mut object = Map::new();
        object.insert(
            "path".to_owned(),
            json!(self.path.to_string_lossy().into_owned()),
        );
        object.insert("arguments".to_owned(), json!(self.arguments));
        Value::Object(object)
    }

    pub fn arguments_for(&self, target: &Path) -> Vec<String> {
        let parsed = parse_command_line_arguments(&self.arguments);
        expand_target_path_argument(&parsed, &target.to_string_lossy())
    }

    pub fn has_target_path(&self) -> bool {
        has_target_path_argument(&parse_command_line_arguments(&self.arguments))
    }
}

pub(crate) fn has_launchable_extension(path: &Path) -> bool {
    path.extension()
        .map(|extension| extension.to_string_lossy().to_lowercase())
        .is_some_and(|extension| WINDOWS_EXECUTABLE_EXTENSIONS.contains(&extension.as_str()))
}

pub fn is_valid_custom_integration_path(path: &Path) -> bool {
    if path.as_os_str().is_empty() {
        return false;
    }
    let is_file = std::fs::symlink_metadata(path)
        .is_ok_and(|metadata| metadata.is_file() || metadata.is_symlink());
    is_file && has_launchable_extension(path)
}

pub fn is_valid_custom_integration(integration: &CustomIntegration) -> bool {
    is_valid_custom_integration_path(&integration.path) && integration.has_target_path()
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use serde_json::json;

    use super::{CustomIntegration, StoredFormat, has_launchable_extension};

    #[test]
    fn reads_the_current_and_the_legacy_stored_formats() {
        let current = json!({ "path": r"C:\e.exe", "arguments": "--new %TARGET_PATH%" });
        let (integration, format) = CustomIntegration::from_stored(&current).unwrap();
        assert_eq!(format, StoredFormat::Current);
        assert_eq!(integration.path, PathBuf::from(r"C:\e.exe"));
        assert_eq!(integration.to_stored(), current);
        let legacy = json!({ "path": r"C:\e.exe", "arguments": ["--new", "%TARGET_PATH%"] });
        let (integration, format) = CustomIntegration::from_stored(&legacy).unwrap();
        assert_eq!(format, StoredFormat::Legacy);
        assert_eq!(integration.arguments, "--new %TARGET_PATH%");
        assert_eq!(CustomIntegration::from_stored(&json!({ "path": 1 })), None);
    }

    #[test]
    fn expands_the_arguments_for_a_target() {
        let integration = CustomIntegration {
            path: PathBuf::from(r"C:\e.exe"),
            arguments: r#"-n "%TARGET_PATH%" --line=1"#.to_owned(),
        };
        assert_eq!(
            integration.arguments_for(Path::new(r"C:\my repo")),
            ["-n", r"C:\my repo", "--line=1"]
        );
        assert!(integration.has_target_path());
        let default = CustomIntegration::with_default_arguments(PathBuf::from(r"C:\e.exe"));
        assert_eq!(default.arguments_for(Path::new(r"C:\r")), [r"C:\r"]);
    }

    #[test]
    fn accepts_only_directly_launchable_extensions() {
        assert!(has_launchable_extension(Path::new(r"C:\tools\Editor.EXE")));
        assert!(has_launchable_extension(Path::new(r"C:\tools\editor.com")));
        assert!(!has_launchable_extension(Path::new(r"C:\tools\editor.cmd")));
        assert!(!has_launchable_extension(Path::new(r"C:\tools\editor")));
    }
}
