use std::path::PathBuf;

use desktop_state::{
    AppState, EditorError, Foldout, IntegrationPopup, LaunchTarget, Popup, Shell, ShellError,
};
use gpui_kit::Context;

use crate::select_repository_named;

const CLEAN_REPOSITORY: &str = "clean-notes";
const CONFLICTED_REPOSITORY: &str = "merge-conflicted";
const MISSING_EDITOR: &str = r"C:\Program Files\Missing Editor\editor.exe";
const MISSING_SHELL: &str = r"C:\Program Files\Git\git-bash.exe";

fn selected_path(state: &AppState, cx: &Context<'_, AppState>) -> PathBuf {
    state
        .selected_repository()
        .map_or_else(PathBuf::new, |selected| {
            selected.read(cx).repository().path.as_path().to_path_buf()
        })
}

fn popup(name: &str, path: PathBuf) -> Option<IntegrationPopup> {
    let popup = match name {
        "integrations-no-editor" => {
            IntegrationPopup::of_editor_error(&EditorError::NoEditorsInstalled)
        }
        "integrations-missing-editor" => {
            IntegrationPopup::of_editor_error(&EditorError::ExecutableMissing {
                target: LaunchTarget::Editor("Visual Studio Code".to_owned()),
                path: PathBuf::from(MISSING_EDITOR),
            })
        }
        "integrations-shell-error" => {
            IntegrationPopup::of_shell_error(&ShellError::ExecutableMissing {
                shell: Shell::GitBash,
                path: PathBuf::from(MISSING_SHELL),
            })
        }
        "integrations-install-git" => IntegrationPopup::InstallGit { path },
        "integrations-open-with" => IntegrationPopup::OpenWithExternalEditor { path },
        _ => return None,
    };
    Some(popup)
}

pub(crate) fn apply(name: &str, state: &mut AppState, cx: &mut Context<'_, AppState>) -> bool {
    if !name.starts_with("integrations-") {
        return false;
    }
    match name {
        "integrations-no-changes" => select_repository_named(state, CLEAN_REPOSITORY, cx),
        "integrations-conflicts" => select_repository_named(state, CONFLICTED_REPOSITORY, cx),
        "integrations-app-menu" => state.show_foldout(Foldout::AppMenu, cx),
        other => {
            if let Some(popup) = popup(other, selected_path(state, cx)) {
                state.show_popup(Popup::Integration(Box::new(popup)), cx);
            }
        }
    }
    true
}
