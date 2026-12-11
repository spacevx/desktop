use std::path::PathBuf;

use super::error::{EditorError, EditorErrorSuggestion, ShellError};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum IntegrationPopup {
    ExternalEditorFailed {
        message: String,
        suggestion: EditorErrorSuggestion,
    },
    OpenShellFailed {
        message: String,
    },
    InstallGit {
        path: PathBuf,
    },
    OpenWithExternalEditor {
        path: PathBuf,
    },
}

impl IntegrationPopup {
    pub fn of_editor_error(error: &EditorError) -> Self {
        Self::ExternalEditorFailed {
            message: error.message(),
            suggestion: error.suggestion(),
        }
    }

    pub fn of_shell_error(error: &ShellError) -> Self {
        Self::OpenShellFailed {
            message: error.message(),
        }
    }
}
