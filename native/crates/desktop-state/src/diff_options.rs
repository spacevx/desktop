use desktop_git::{Git, GitError, WhitespaceChanges, get_working_directory_diff};
use desktop_models::{Diff, Repository, WorkingDirectoryFileChange};
use desktop_storage::preferences;
use gpui_kit::{App, AppContext, Global};

use crate::{Services, StateError, Storage};

const HIDE_WHITESPACE_KEY: &str = "hide-whitespace-in-changes-diff";
const SIDE_BY_SIDE_KEY: &str = "show-side-by-side-diff";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum WhitespaceVisibility {
    #[default]
    Shown,
    Hidden,
}

impl WhitespaceVisibility {
    const fn of_hidden(is_hidden: bool) -> Self {
        if is_hidden { Self::Hidden } else { Self::Shown }
    }

    const fn is_hidden(self) -> bool {
        match self {
            Self::Shown => false,
            Self::Hidden => true,
        }
    }

    const fn changes(self) -> WhitespaceChanges {
        match self {
            Self::Shown => WhitespaceChanges::Shown,
            Self::Hidden => WhitespaceChanges::Hidden,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum DiffLayout {
    #[default]
    Unified,
    SideBySide,
}

impl DiffLayout {
    const fn of_side_by_side(is_side_by_side: bool) -> Self {
        if is_side_by_side {
            Self::SideBySide
        } else {
            Self::Unified
        }
    }

    const fn is_side_by_side(self) -> bool {
        match self {
            Self::Unified => false,
            Self::SideBySide => true,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct DiffOptions {
    pub whitespace: WhitespaceVisibility,
    pub layout: DiffLayout,
}

impl Global for DiffOptions {}

fn load(storage: &Storage) -> Result<DiffOptions, StateError> {
    storage.run(|database| {
        let is_hidden = preferences::get_boolean(database, HIDE_WHITESPACE_KEY)?;
        let is_side_by_side = preferences::get_boolean(database, SIDE_BY_SIDE_KEY)?;
        Ok(DiffOptions {
            whitespace: WhitespaceVisibility::of_hidden(is_hidden.unwrap_or_default()),
            layout: DiffLayout::of_side_by_side(is_side_by_side.unwrap_or_default()),
        })
    })
}

fn save(storage: &Storage, options: DiffOptions) -> Result<(), StateError> {
    storage.run(|database| {
        preferences::set_boolean(
            database,
            HIDE_WHITESPACE_KEY,
            options.whitespace.is_hidden(),
        )?;
        preferences::set_boolean(database, SIDE_BY_SIDE_KEY, options.layout.is_side_by_side())
    })
}

impl DiffOptions {
    pub fn install(cx: &mut App) {
        let options = load(&Services::get(cx).storage).unwrap_or_else(|error| {
            log::error!("Could not read the diff options: {error}");
            Self::default()
        });
        cx.set_global(options);
    }

    pub fn get(cx: &App) -> Self {
        cx.try_global::<Self>().copied().unwrap_or_default()
    }

    pub fn set_layout(layout: DiffLayout, cx: &mut App) {
        let options = Self {
            layout,
            ..Self::get(cx)
        };
        Self::store(options, cx);
    }

    pub fn set_whitespace(whitespace: WhitespaceVisibility, cx: &mut App) {
        let options = Self {
            whitespace,
            ..Self::get(cx)
        };
        Self::store(options, cx);
    }

    fn store(options: Self, cx: &mut App) {
        if Self::get(cx) == options {
            return;
        }
        cx.set_global(options);
        let storage = Services::get(cx).storage;
        cx.background_spawn(async move {
            if let Err(error) = save(&storage, options) {
                log::error!("Could not save the diff options: {error}");
            }
        })
        .detach();
    }
}

pub async fn load_changes_diff(
    git: &Git,
    repository: &Repository,
    file: &WorkingDirectoryFileChange,
    whitespace: WhitespaceVisibility,
) -> Result<Diff, GitError> {
    get_working_directory_diff(git, repository, file, whitespace.changes()).await
}

#[cfg(test)]
mod tests;
