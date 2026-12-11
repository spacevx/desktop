use std::{io, path::PathBuf};

use super::Shell;

pub const SUGGESTED_EDITOR_NAME: &str = "Visual Studio Code";
pub const SUGGESTED_EDITOR_URL: &str = "https://code.visualstudio.com";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LaunchTarget {
    Editor(String),
    CustomEditor(PathBuf),
}

impl LaunchTarget {
    fn description(&self) -> String {
        match self {
            Self::Editor(name) => format!("'{name}'"),
            Self::CustomEditor(path) => format!("custom editor at path '{}'", path.display()),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditorErrorSuggestion {
    Nothing,
    DefaultEditor,
    Preferences,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EditorError {
    NoEditorsInstalled,
    EditorNotFound(String),
    ExecutableMissing { target: LaunchTarget, path: PathBuf },
    PermissionDenied(LaunchTarget),
    LaunchFailed(LaunchTarget),
}

impl EditorError {
    pub(crate) fn of_spawn(target: LaunchTarget, error: &io::Error) -> Self {
        log::error!("Error while launching {}: {error}", target.description());
        if error.kind() == io::ErrorKind::PermissionDenied {
            Self::PermissionDenied(target)
        } else {
            Self::LaunchFailed(target)
        }
    }

    pub fn message(&self) -> String {
        match self {
            Self::NoEditorsInstalled => format!(
                "No suitable editors installed for GitHub Desktop to launch. Install {SUGGESTED_EDITOR_NAME} for your platform and restart GitHub Desktop to try again."
            ),
            Self::EditorNotFound(name) => format!(
                "The editor '{name}' could not be found. Please open Options and choose an available editor."
            ),
            Self::ExecutableMissing { target, path } => format!(
                "Could not find executable for {} at path '{}'. Please open Options and select an available editor.",
                target.description(),
                path.display()
            ),
            Self::PermissionDenied(target) => format!(
                "GitHub Desktop doesn't have the proper permissions to start {}. Please open Options and try another editor.",
                target.description()
            ),
            Self::LaunchFailed(target) => format!(
                "Something went wrong while trying to start {}. Please open Options and try another editor.",
                target.description()
            ),
        }
    }

    pub const fn suggestion(&self) -> EditorErrorSuggestion {
        match self {
            Self::NoEditorsInstalled => EditorErrorSuggestion::DefaultEditor,
            Self::EditorNotFound(_)
            | Self::ExecutableMissing { .. }
            | Self::PermissionDenied(_)
            | Self::LaunchFailed(_) => EditorErrorSuggestion::Preferences,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShellError {
    ExecutableMissing { shell: Shell, path: PathBuf },
    CustomExecutableMissing(PathBuf),
    LaunchFailed(String),
}

impl ShellError {
    pub fn message(&self) -> String {
        match self {
            Self::ExecutableMissing { shell, path } => format!(
                "Could not find executable for '{}' at path '{}'.  Please open Options and select an available shell.",
                shell.label(),
                path.display()
            ),
            Self::CustomExecutableMissing(path) => format!(
                "Could not find executable for custom shell at path '{}'.  Please open Options and select an available shell.",
                path.display()
            ),
            Self::LaunchFailed(message) => message.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{io, path::PathBuf};

    use super::{EditorError, EditorErrorSuggestion, LaunchTarget, ShellError};
    use crate::Shell;

    #[test]
    fn words_editor_errors_as_desktop_does() {
        assert_eq!(
            EditorError::NoEditorsInstalled.message(),
            "No suitable editors installed for GitHub Desktop to launch. Install Visual Studio Code for your platform and restart GitHub Desktop to try again."
        );
        assert_eq!(
            EditorError::NoEditorsInstalled.suggestion(),
            EditorErrorSuggestion::DefaultEditor
        );
        let missing = EditorError::ExecutableMissing {
            target: LaunchTarget::Editor("Zed".to_owned()),
            path: PathBuf::from(r"C:\Zed\zed.exe"),
        };
        assert_eq!(
            missing.message(),
            r"Could not find executable for 'Zed' at path 'C:\Zed\zed.exe'. Please open Options and select an available editor."
        );
        assert_eq!(missing.suggestion(), EditorErrorSuggestion::Preferences);
        let custom = LaunchTarget::CustomEditor(PathBuf::from(r"C:\tools\e.exe"));
        let denied = io::Error::from(io::ErrorKind::PermissionDenied);
        assert_eq!(
            EditorError::of_spawn(custom.clone(), &denied).message(),
            r"GitHub Desktop doesn't have the proper permissions to start custom editor at path 'C:\tools\e.exe'. Please open Options and try another editor."
        );
        let other = io::Error::from(io::ErrorKind::NotFound);
        assert_eq!(
            EditorError::of_spawn(custom, &other).message(),
            r"Something went wrong while trying to start custom editor at path 'C:\tools\e.exe'. Please open Options and try another editor."
        );
        assert_eq!(
            EditorError::EditorNotFound("Atom".to_owned()).message(),
            "The editor 'Atom' could not be found. Please open Options and choose an available editor."
        );
    }

    #[test]
    fn words_shell_errors_as_desktop_does() {
        let missing = ShellError::ExecutableMissing {
            shell: Shell::GitBash,
            path: PathBuf::from(r"C:\Git\git-bash.exe"),
        };
        assert_eq!(
            missing.message(),
            r"Could not find executable for 'Git Bash' at path 'C:\Git\git-bash.exe'.  Please open Options and select an available shell."
        );
        assert_eq!(
            ShellError::CustomExecutableMissing(PathBuf::from(r"C:\s.exe")).message(),
            r"Could not find executable for custom shell at path 'C:\s.exe'.  Please open Options and select an available shell."
        );
    }
}
