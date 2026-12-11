use desktop_kit::icons::{IconSymbol, octicons};
use desktop_models::Repository;
use desktop_state::{AppState, CloningRepository, repository_display_title};
use gpui_kit::{App, SharedString, prelude::FluentBuilder};

use super::{
    button::{Disclosure, IconMotion, ToolbarButton},
    repository_list::open_repository_menu,
};

const DESCRIPTION: &str = "Current repository";
const SELECT_A_REPOSITORY: &str = "Select a repository";
const NO_REPOSITORIES: &str = "No repositories";

pub(crate) const fn repository_icon(repository: &Repository) -> IconSymbol {
    if repository.is_missing {
        return octicons::ALERT;
    }
    let Some(github_repository) = &repository.github_repository else {
        return octicons::DEVICE_DESKTOP;
    };
    if matches!(github_repository.is_private, Some(true)) {
        octicons::LOCK
    } else if github_repository.parent.is_some() {
        octicons::REPO_FORKED
    } else {
        octicons::REPO
    }
}

fn cloning_title(cloning: &CloningRepository) -> String {
    cloning.path.file_name().map_or_else(
        || cloning.url.clone(),
        |name| name.to_string_lossy().into_owned(),
    )
}

struct Shown {
    icon: IconSymbol,
    title: String,
    tooltip: Option<String>,
}

fn shown(state: &AppState, cx: &App) -> Shown {
    if let Some(cloning) = state.cloning() {
        return Shown {
            icon: octicons::DESKTOP_DOWNLOAD,
            title: cloning_title(cloning),
            tooltip: Some(cloning.path.display().to_string()),
        };
    }
    if let Some(selected) = state.selected_repository() {
        let selected = selected.read(cx);
        let repository = selected.repository();
        let icon = if selected.is_missing() {
            octicons::ALERT
        } else {
            repository_icon(repository)
        };
        return Shown {
            icon,
            title: repository_display_title(repository),
            tooltip: Some(repository.path.as_path().display().to_string()),
        };
    }
    let title = if state.repositories().is_empty() {
        NO_REPOSITORIES
    } else {
        SELECT_A_REPOSITORY
    };
    Shown {
        icon: octicons::REPO,
        title: title.to_owned(),
        tooltip: None,
    }
}

pub(crate) fn repository_button(
    state: &AppState,
    disclosure: Disclosure,
    cx: &App,
) -> ToolbarButton {
    let shown = shown(state, cx);
    let tooltip = match disclosure {
        Disclosure::Open => None,
        Disclosure::Hidden | Disclosure::Closed => shown.tooltip.map(SharedString::from),
    };
    let selected = state
        .selected_repository()
        .map(|selected| selected.read(cx).repository().clone());
    ToolbarButton::new("repository-toolbar-button", shown.title)
        .description(DESCRIPTION)
        .icon(shown.icon, IconMotion::Still)
        .tooltip(tooltip)
        .disclosure(disclosure)
        .when_some(selected, |button, repository| {
            button.on_context_menu(move |_, window, cx| {
                open_repository_menu(repository.clone(), window, cx);
            })
        })
}
