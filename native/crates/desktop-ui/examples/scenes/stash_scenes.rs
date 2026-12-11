use std::{cell::Cell, rc::Rc, sync::Arc};

use desktop_git::StashEntry;
use desktop_models::{
    AppFileStatus, AppFileStatusDetail, DiffSelection, InitialSelection, TextDiff,
    WorkingDirectoryFileChange,
};
use desktop_state::{
    AppState, ConfirmationSetting, DiscardRequest, DiscardScope, DiscardSelectionRequest, Popup,
    RepositoryState, Tip,
};
use gpui_kit::{Context, Entity};

const STASH_REPOSITORY: &str = "stash-fixture";
const TARGET_BRANCH: &str = "feature/stash";
const MANY_FILES: usize = 14;

fn file(path: &str, detail: AppFileStatusDetail) -> WorkingDirectoryFileChange {
    WorkingDirectoryFileChange::new(
        path.to_owned(),
        AppFileStatus::new(detail),
        DiffSelection::from_initial_selection(InitialSelection::All),
    )
}

fn sample_files() -> Vec<WorkingDirectoryFileChange> {
    vec![
        file("NOTES.md", AppFileStatusDetail::Modified),
        file("scratch.txt", AppFileStatusDetail::Untracked),
    ]
}

fn many_files() -> Vec<WorkingDirectoryFileChange> {
    (1..=MANY_FILES)
        .map(|index| {
            file(
                &format!("src/module_{index}.rs"),
                AppFileStatusDetail::Modified,
            )
        })
        .collect()
}

fn discard(files: Vec<WorkingDirectoryFileChange>, scope: DiscardScope) -> Popup {
    let setting = match scope {
        DiscardScope::Selected if files.len() == 1 => ConfirmationSetting::Shown,
        DiscardScope::Selected | DiscardScope::All => ConfirmationSetting::Hidden,
    };
    Popup::ConfirmDiscardChanges(Box::new(DiscardRequest {
        files,
        scope,
        setting,
    }))
}

fn sample_stash() -> StashEntry {
    StashEntry {
        name: "stash@{0}".to_owned(),
        stash_sha: "0000000000000000000000000000000000000000".to_owned(),
        branch_name: "main".to_owned(),
        tree: "0000000000000000000000000000000000000000".to_owned(),
        parents: Vec::new(),
    }
}

fn discard_selection() -> Popup {
    Popup::ConfirmDiscardSelection(Box::new(DiscardSelectionRequest {
        file: file("NOTES.md", AppFileStatusDetail::Modified),
        diff: Arc::new(TextDiff::default()),
        selection: DiffSelection::from_initial_selection(InitialSelection::None),
    }))
}

fn once_loaded(
    repository: &Entity<RepositoryState>,
    cx: &mut Context<'_, AppState>,
    action: fn(&mut AppState, &Entity<RepositoryState>, &mut Context<'_, AppState>) -> bool,
) {
    let is_done = Rc::new(Cell::new(false));
    cx.observe(repository, move |state, repository, cx| {
        if !is_done.get() && action(state, &repository, cx) {
            is_done.set(true);
        }
    })
    .detach();
}

fn show_stash(
    _state: &mut AppState,
    repository: &Entity<RepositoryState>,
    cx: &mut Context<'_, AppState>,
) -> bool {
    let has_files = !repository.read(cx).stash().loaded_files().is_empty();
    if has_files {
        repository.update(cx, RepositoryState::show_stash);
    }
    has_files
}

fn switch_branch(
    state: &mut AppState,
    repository: &Entity<RepositoryState>,
    cx: &mut Context<'_, AppState>,
) -> bool {
    let repository = repository.read(cx);
    let is_ready = matches!(repository.tip(), Tip::Valid(_))
        && repository.stash().entry().is_some()
        && !repository.changes().working_directory().files().is_empty();
    let target = repository
        .branches()
        .iter()
        .find(|branch| branch.name.as_str() == TARGET_BRANCH)
        .cloned();
    match target.filter(|_| is_ready) {
        Some(branch) => {
            let branch = Box::new(branch);
            state.show_popup(Popup::StashAndSwitchBranch { branch }, cx);
            true
        }
        None => false,
    }
}

pub(crate) fn apply(name: &str, state: &mut AppState, cx: &mut Context<'_, AppState>) -> bool {
    let popup = match name {
        "discard-file" => Some(discard(
            sample_files().into_iter().take(1).collect(),
            DiscardScope::Selected,
        )),
        "discard-all" => Some(discard(sample_files(), DiscardScope::All)),
        "discard-many" => Some(discard(many_files(), DiscardScope::Selected)),
        "discard-selection" => Some(discard_selection()),
        "discard-retry" => Some(Popup::DiscardChangesRetry {
            files: sample_files(),
        }),
        "stash-discard" => Some(Popup::ConfirmDiscardStash {
            stash: Box::new(sample_stash()),
        }),
        "stash-overwrite" => Some(Popup::ConfirmOverwriteStash { branch: None }),
        "stash-row" | "stash-view" | "stash-switch-branch" => None,
        _ => return false,
    };
    crate::select_repository_named(state, STASH_REPOSITORY, cx);
    if let Some(popup) = popup {
        state.show_popup(popup, cx);
        return true;
    }
    let Some(repository) = state.selected_repository().cloned() else {
        return true;
    };
    match name {
        "stash-view" => once_loaded(&repository, cx, show_stash),
        "stash-switch-branch" => once_loaded(&repository, cx, switch_branch),
        _ => {}
    }
    true
}
