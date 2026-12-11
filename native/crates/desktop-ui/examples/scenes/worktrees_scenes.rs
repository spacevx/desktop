use std::path::PathBuf;

use desktop_models::{WorktreeEntry, WorktreeKind};
use desktop_state::{
    AppState, DeleteWorktreeOptions, Foldout, Popup, WorktreePopup, WorktreePresence,
};
use gpui_kit::Context;

use crate::select_repository_named;

const REPOSITORY: &str = "worktrees-fixture";
const SINGLE_REPOSITORY: &str = "desktop-fixture";

fn linked_path(state: &AppState, suffix: &str, cx: &Context<'_, AppState>) -> Option<PathBuf> {
    let selected = state.selected_repository()?.read(cx);
    let main = selected.repository().path.as_path();
    Some(main.parent()?.join(format!("{REPOSITORY}-{suffix}")))
}

fn linked_entry(path: PathBuf) -> WorktreeEntry {
    WorktreeEntry {
        path,
        head: String::new(),
        branch: None,
        is_detached: false,
        kind: WorktreeKind::Linked,
        is_locked: false,
        is_prunable: false,
    }
}

fn show(popup: WorktreePopup, state: &mut AppState, cx: &mut Context<'_, AppState>) {
    state.show_popup(Popup::Worktree(Box::new(popup)), cx);
}

fn delete_popup(path: PathBuf, presence: WorktreePresence) -> WorktreePopup {
    WorktreePopup::Delete {
        path,
        options: DeleteWorktreeOptions {
            presence,
            ..DeleteWorktreeOptions::default()
        },
    }
}

fn apply_with_path(name: &str, state: &mut AppState, cx: &mut Context<'_, AppState>) -> Option<()> {
    match name {
        "worktrees-switched" => {
            let path = linked_path(state, "feature", cx)?;
            state.switch_worktree(linked_entry(path), cx).detach();
        }
        "worktrees-rename" => {
            let path = linked_path(state, "feature", cx)?;
            show(WorktreePopup::Rename { path }, state, cx);
        }
        "worktrees-delete" => {
            let path = linked_path(state, "feature", cx)?;
            show(delete_popup(path, WorktreePresence::OnDisk), state, cx);
        }
        "worktrees-delete-missing" => {
            let path = linked_path(state, "missing", cx)?;
            show(delete_popup(path, WorktreePresence::Missing), state, cx);
        }
        "worktrees-delete-failed" => {
            let path = linked_path(state, "dirty", cx)?;
            let options = DeleteWorktreeOptions::default();
            state.delete_worktree(path, options, cx).detach();
        }
        _ => return None,
    }
    Some(())
}

pub(crate) fn apply(name: &str, state: &mut AppState, cx: &mut Context<'_, AppState>) -> bool {
    if !name.starts_with("worktrees-") {
        return false;
    }
    if name == "worktrees-single" {
        select_repository_named(state, SINGLE_REPOSITORY, cx);
        return true;
    }
    select_repository_named(state, REPOSITORY, cx);
    match name {
        "worktrees-closed" => {}
        "worktrees-open" => state.show_foldout(Foldout::Worktree, cx),
        "worktrees-add" => show(
            WorktreePopup::Add {
                initial_branch_name: None,
            },
            state,
            cx,
        ),
        "worktrees-add-existing" => show(
            WorktreePopup::Add {
                initial_branch_name: Some("feature/worktrees".to_owned()),
            },
            state,
            cx,
        ),
        _ => {
            if apply_with_path(name, state, cx).is_none() {
                log::warn!("unknown worktree scene {name}");
            }
        }
    }
    true
}
