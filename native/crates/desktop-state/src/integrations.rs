mod arguments;
mod custom;
mod editors;
mod error;
mod launch;
mod open_with;
mod opening;
mod paths;
mod popup;
mod preferences;
mod probe;
mod shells;
mod store;

pub use self::{
    arguments::{
        TARGET_PATH_ARGUMENT, expand_target_path_argument, has_target_path_argument,
        parse_command_line_arguments,
    },
    custom::{
        CustomIntegration, WINDOWS_EXECUTABLE_EXTENSIONS, is_valid_custom_integration,
        is_valid_custom_integration_path,
    },
    editors::{
        FoundEditor, SelectedEditor, find_editor_or_default, selected_editor_after_detection,
    },
    error::{
        EditorError, EditorErrorSuggestion, LaunchTarget, SUGGESTED_EDITOR_NAME,
        SUGGESTED_EDITOR_URL, ShellError,
    },
    open_with::{
        ArgumentsProblem, CONFIGURE_CUSTOM_EDITOR_LABEL, INVALID_PATH_MESSAGE, OpenWithSelection,
        arguments_problem,
    },
    popup::IntegrationPopup,
    preferences::{IntegrationPreferences, IntegrationSource},
    shells::{FoundShell, Shell, find_shell_or_default},
    store::{EditorChoice, GitWarning, Integrations},
};

pub const DEFAULT_EDITOR_LABEL: &str = "Open in external editor";
pub const DEFAULT_SHELL_LABEL: &str = "Open in shell";
pub const INSTALL_GIT_URL: &str = "https://help.github.com/articles/set-up-git/#setting-up-git";

pub fn open_in_editor_label(editor: Option<&str>) -> String {
    editor.map_or_else(
        || DEFAULT_EDITOR_LABEL.to_owned(),
        |editor| format!("Open in {editor}"),
    )
}

pub fn open_in_shell_label(shell: Option<&str>) -> String {
    shell.map_or_else(
        || DEFAULT_SHELL_LABEL.to_owned(),
        |shell| format!("Open in {shell}"),
    )
}
