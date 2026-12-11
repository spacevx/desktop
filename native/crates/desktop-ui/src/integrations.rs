use std::path::{Path, PathBuf};

use desktop_state::{
    AppState, GitWarning, IntegrationPopup, Integrations, Popup, RepositoryState,
    open_in_editor_label, open_in_shell_label,
};
use gpui_kit::{App, Entity, MouseDownEvent, Window};

const GIT_SEPARATOR: char = '/';
const DOUBLE_CLICK_COUNT: usize = 2;

const fn is_double_click(click_count: usize) -> bool {
    click_count == DOUBLE_CLICK_COUNT
}

pub(crate) fn repository_file_path(root: &Path, relative: &str) -> PathBuf {
    relative
        .split(GIT_SEPARATOR)
        .fold(root.to_path_buf(), |path, component| path.join(component))
}

pub(crate) fn editor_on_double_click(
    repository: Entity<RepositoryState>,
    relative: String,
) -> impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static {
    move |event, _window, cx| {
        if is_double_click(event.click_count) && !event.modifiers.modified() {
            open_repository_file_in_editor(&repository, &relative, cx);
        }
    }
}

pub(crate) fn open_repository_file_in_editor(
    repository: &Entity<RepositoryState>,
    relative: &str,
    cx: &mut App,
) {
    let root = repository
        .read(cx)
        .repository()
        .path
        .as_path()
        .to_path_buf();
    open_in_external_editor(&repository_file_path(&root, relative), cx);
}

pub(crate) fn editor_label(cx: &App) -> String {
    Integrations::try_global(cx).map_or_else(
        || open_in_editor_label(None),
        |integrations| open_in_editor_label(integrations.read(cx).editor_label()),
    )
}

pub(crate) fn shell_label(cx: &App) -> String {
    Integrations::try_global(cx).map_or_else(
        || open_in_shell_label(None),
        |integrations| open_in_shell_label(integrations.read(cx).shell_label()),
    )
}

pub(crate) fn resolved_editor(cx: &App) -> Option<String> {
    let integrations = Integrations::try_global(cx)?;
    integrations.read(cx).resolved_editor().map(str::to_owned)
}

pub(crate) fn open_in_external_editor(path: &Path, cx: &mut App) {
    let path = path.to_path_buf();
    if let Some(integrations) = Integrations::try_global(cx) {
        integrations.update(cx, |integrations, cx| {
            integrations.open_in_external_editor(path, cx);
        });
    }
}

pub(crate) fn open_in_shell(path: &Path, cx: &mut App) {
    let path = path.to_path_buf();
    if let Some(integrations) = Integrations::try_global(cx) {
        integrations.update(cx, |integrations, cx| {
            integrations.open_in_shell(path, GitWarning::Check, cx);
        });
    }
}

pub(crate) fn open_with_external_editor(path: PathBuf, cx: &mut App) {
    let popup = IntegrationPopup::OpenWithExternalEditor { path };
    AppState::global(cx).update(cx, |state, cx| {
        state.show_popup(Popup::Integration(Box::new(popup)), cx);
    });
}

pub(crate) fn selected_repository_path(cx: &App) -> Option<PathBuf> {
    let repository = AppState::global(cx)
        .read(cx)
        .selected_repository()?
        .read(cx);
    Some(repository.repository().path.as_path().to_path_buf())
}
