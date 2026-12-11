mod entries;

use std::path::PathBuf;

use desktop_state::{
    AppState, DiscardOrigin, OverwriteConfirmation, RepositoryState, SelectionGesture,
    normalize_path,
};
use desktop_win::context_menu::{self, Entry, MenuOwner};
use gpui_kit::{App, ClipboardItem, Entity, Window};

use self::entries::{
    DiscardPrompt, HeaderContext, MenuAction, MenuEntry, MenuFile, file_menu, header_menu,
};
use super::selection::{self, Inclusion};
use crate::integrations::{editor_label, open_in_external_editor};

const END_OF_LINE: &str = "\r\n";
const GIT_SEPARATOR: char = '/';

struct MenuTarget {
    repository: Entity<RepositoryState>,
    root: PathBuf,
    clicked: MenuFile,
    files: Vec<MenuFile>,
}

fn discard_files(repository: &Entity<RepositoryState>, paths: &[String], cx: &mut App) {
    let files: Vec<_> = repository
        .read(cx)
        .changes()
        .working_directory()
        .files()
        .iter()
        .filter(|file| paths.contains(&file.path))
        .cloned()
        .collect();
    let origin = if files.len() == 1 {
        DiscardOrigin::SingleFile
    } else {
        DiscardOrigin::SeveralFiles
    };
    AppState::global(cx).update(cx, |state, cx| {
        state.request_discard(repository, files, origin, cx);
    });
}

fn discard_all(repository: &Entity<RepositoryState>, cx: &mut App) {
    let files = repository
        .read(cx)
        .changes()
        .working_directory()
        .files()
        .to_vec();
    AppState::global(cx).update(cx, |state, cx| {
        state.request_discard(repository, files, DiscardOrigin::SeveralFiles, cx);
    });
}

fn stash_all(repository: &Entity<RepositoryState>, cx: &mut App) {
    repository
        .update(cx, |repository, cx| {
            repository.stash_all_changes(OverwriteConfirmation::AskFirst, cx)
        })
        .detach();
}

impl MenuTarget {
    fn full_path(&self, file: &MenuFile) -> PathBuf {
        file.path
            .split(GIT_SEPARATOR)
            .fold(self.root.clone(), |path, component| path.join(component))
    }

    fn copy(&self, describe: impl Fn(&MenuFile) -> String, cx: &App) {
        let paths: Vec<String> = self.files.iter().map(describe).collect();
        cx.write_to_clipboard(ClipboardItem::new_string(paths.join(END_OF_LINE)));
    }

    fn perform(&self, action: MenuAction, cx: &mut App) {
        match action {
            MenuAction::CopyPaths => self.copy(
                |file| self.full_path(file).to_string_lossy().into_owned(),
                cx,
            ),
            MenuAction::CopyRelativePaths => self.copy(|file| normalize_path(&file.path), cx),
            MenuAction::IncludeSelected => {
                selection::set_selected_files(&self.repository, Inclusion::Included, cx);
            }
            MenuAction::ExcludeSelected => {
                selection::set_selected_files(&self.repository, Inclusion::Excluded, cx);
            }
            MenuAction::RevealInExplorer => cx.reveal_path(&self.full_path(&self.clicked)),
            MenuAction::OpenInExternalEditor => {
                open_in_external_editor(&self.full_path(&self.clicked), cx);
            }
            MenuAction::OpenWithDefaultProgram => {
                cx.open_with_system(&self.full_path(&self.clicked));
            }
            MenuAction::DiscardSelected => {
                let paths: Vec<String> = self.files.iter().map(|file| file.path.clone()).collect();
                discard_files(&self.repository, &paths, cx);
            }
            MenuAction::DiscardAll => discard_all(&self.repository, cx),
            MenuAction::StashAll => stash_all(&self.repository, cx),
        }
    }
}

enum Target {
    Files(MenuTarget),
    Header(Entity<RepositoryState>),
}

impl Target {
    fn perform(&self, action: MenuAction, cx: &mut App) {
        match self {
            Self::Files(target) => target.perform(action, cx),
            Self::Header(repository) => match action {
                MenuAction::DiscardAll => discard_all(repository, cx),
                MenuAction::StashAll => stash_all(repository, cx),
                MenuAction::CopyPaths
                | MenuAction::CopyRelativePaths
                | MenuAction::IncludeSelected
                | MenuAction::ExcludeSelected
                | MenuAction::RevealInExplorer
                | MenuAction::OpenInExternalEditor
                | MenuAction::OpenWithDefaultProgram
                | MenuAction::DiscardSelected => {}
            },
        }
    }
}

fn show(entries: Vec<MenuEntry>, target: Target, window: &Window, cx: &mut App) {
    let owner = match MenuOwner::of(window) {
        Ok(owner) => owner,
        Err(error) => {
            log::error!("cannot open the changes context menu: {error}");
            return;
        }
    };
    let native: Vec<Entry> = entries.iter().map(MenuEntry::native).collect();
    cx.spawn(async move |cx| {
        let chosen = match context_menu::show(owner, &native) {
            Ok(chosen) => chosen,
            Err(error) => {
                log::error!("cannot show the changes context menu: {error}");
                return;
            }
        };
        let entry = chosen.and_then(|index| entries.get(index));
        if let Some(MenuEntry::Item {
            action: Some(action),
            ..
        }) = entry
        {
            let action = *action;
            cx.update(|cx| target.perform(action, cx));
        }
    })
    .detach();
}

pub(super) fn open_for_file(
    repository: &Entity<RepositoryState>,
    row: usize,
    window: &Window,
    cx: &mut App,
) {
    let state = repository.read(cx);
    let changes = state.changes();
    let files = changes.working_directory().files();
    let Some(clicked) = files.get(row).filter(|_| !state.is_committing()) else {
        return;
    };
    let is_within_selection = changes.is_selected(&clicked.id());
    let selected: Vec<MenuFile> = if is_within_selection {
        selection::selected_rows(state)
            .into_iter()
            .filter_map(|selected| files.get(selected))
            .map(MenuFile::of)
            .collect()
    } else {
        vec![MenuFile::of(clicked)]
    };
    let target = MenuTarget {
        repository: repository.clone(),
        root: state.repository().path.as_path().to_path_buf(),
        clicked: MenuFile::of(clicked),
        files: selected,
    };
    if !is_within_selection {
        selection::click_row(repository, row, SelectionGesture::Replace, cx);
    }
    let prompt = if AppState::global(cx)
        .read(cx)
        .confirmations()
        .discard_changes
    {
        DiscardPrompt::Ask
    } else {
        DiscardPrompt::Skip
    };
    show(
        file_menu(&target.clicked, &target.files, prompt, &editor_label(cx)),
        Target::Files(target),
        window,
        cx,
    );
}

pub(super) fn open_for_header(repository: &Entity<RepositoryState>, window: &Window, cx: &mut App) {
    let state = repository.read(cx);
    if state.is_committing() {
        return;
    }
    let context = HeaderContext {
        has_changes: !state.changes().working_directory().files().is_empty(),
        can_stash: state.can_stash_all_changes(),
        has_stash: state.stash().entry().is_some(),
    };
    show(
        header_menu(context),
        Target::Header(repository.clone()),
        window,
        cx,
    );
}
