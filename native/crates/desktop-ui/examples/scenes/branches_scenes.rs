use std::{cell::Cell, rc::Rc};

use desktop_models::Branch;
use desktop_state::{
    AppState, BranchPopup, Foldout, Popup, RemoteBranchPresence, RepositoryState, TargetCommit,
};
use gpui_kit::{Context, Entity};

const MAIN_REPOSITORY: &str = "desktop-fixture";
const TRACKED_REPOSITORY: &str = "branches-fixture";
const DETACHED_REPOSITORY: &str = "branches-detached";
const MAIN_TIP_SUMMARY: &str = "Expose the version";
const LONG_TAG_LENGTH: usize = 246;

type PopupBuilder = fn(&RepositoryState) -> Option<BranchPopup>;

fn named(repository: &RepositoryState, name: &str) -> Option<Branch> {
    repository.find_branch(name).cloned()
}

fn create_named(name: &str) -> BranchPopup {
    BranchPopup::CreateBranch {
        initial_name: name.to_owned(),
        target: None,
    }
}

fn tag_named(repository: &RepositoryState, name: &str) -> Option<BranchPopup> {
    let target = repository.tip().branch()?.tip.clone();
    Some(BranchPopup::CreateTag {
        target,
        initial_name: name.to_owned(),
    })
}

fn create_from_commit(repository: &RepositoryState) -> Option<BranchPopup> {
    let sha = repository.tip().branch()?.tip.clone();
    Some(BranchPopup::create_branch_from_commit(TargetCommit {
        sha,
        summary: MAIN_TIP_SUMMARY.to_owned(),
    }))
}

fn delete(
    repository: &RepositoryState,
    name: &str,
    remote: RemoteBranchPresence,
) -> Option<BranchPopup> {
    let branch = named(repository, name)?;
    Some(BranchPopup::DeleteBranch { branch, remote })
}

fn main_scene(name: &str) -> Option<PopupBuilder> {
    let builder: PopupBuilder = match name {
        "branches-create" => |_| Some(BranchPopup::create_branch()),
        "branches-create-sanitized" => |_| Some(create_named("my new  branch")),
        "branches-create-invalid" => |_| Some(create_named("/")),
        "branches-create-exists" => |_| Some(create_named("feature/toolbar")),
        "branches-create-remote" => |_| Some(create_named("release-1.0")),
        "branches-create-commit" => create_from_commit,
        "branches-rename" => |repository| {
            named(repository, "fix/typo-in-readme")
                .map(|branch| BranchPopup::RenameBranch { branch })
        },
        "branches-rename-tracking" => |repository| {
            named(repository, "main").map(|branch| BranchPopup::RenameBranch { branch })
        },
        "branches-delete-local" => |repository| {
            delete(
                repository,
                "fix/typo-in-readme",
                RemoteBranchPresence::Missing,
            )
        },
        "branches-delete-remote" => |repository| {
            named(repository, "origin/release-1.0")
                .map(|branch| BranchPopup::DeleteRemoteBranch { branch })
        },
        _ => return None,
    };
    Some(builder)
}

fn tracked_scene(name: &str) -> Option<PopupBuilder> {
    let builder: PopupBuilder = match name {
        "branches-create-choice" => |_| Some(BranchPopup::create_branch()),
        "branches-delete" => {
            |repository| delete(repository, "feature/tracked", RemoteBranchPresence::Exists)
        }
        "branches-tag" => |repository| tag_named(repository, ""),
        "branches-tag-exists" => |repository| tag_named(repository, "v1.0"),
        "branches-tag-long" => |repository| tag_named(repository, &"a".repeat(LONG_TAG_LENGTH)),
        "branches-tag-delete" => |_| {
            Some(BranchPopup::DeleteTag {
                name: "v1.0".to_owned(),
            })
        },
        _ => return None,
    };
    Some(builder)
}

fn scene(name: &str) -> Option<(&'static str, PopupBuilder)> {
    if let Some(builder) = main_scene(name) {
        return Some((MAIN_REPOSITORY, builder));
    }
    if let Some(builder) = tracked_scene(name) {
        return Some((TRACKED_REPOSITORY, builder));
    }
    let detached: PopupBuilder = |_| Some(BranchPopup::create_branch());
    (name == "branches-create-detached").then_some((DETACHED_REPOSITORY, detached))
}

fn once_loaded(
    repository: &Entity<RepositoryState>,
    cx: &mut Context<'_, AppState>,
    build: PopupBuilder,
) {
    let is_done = Rc::new(Cell::new(false));
    cx.observe(repository, move |state, repository, cx| {
        if is_done.get() || !repository.read(cx).has_loaded() {
            return;
        }
        if let Some(popup) = build(repository.read(cx)) {
            is_done.set(true);
            state.show_popup(Popup::Branches(Box::new(popup)), cx);
        }
    })
    .detach();
}

pub(crate) fn apply(name: &str, state: &mut AppState, cx: &mut Context<'_, AppState>) -> bool {
    if name == "branches-no-branches" || name == "branches-foldout" {
        state.show_foldout(Foldout::Branch, cx);
        return true;
    }
    let Some((repository_name, build)) = scene(name) else {
        return false;
    };
    crate::select_repository_named(state, repository_name, cx);
    if let Some(repository) = state.selected_repository().cloned() {
        once_loaded(&repository, cx, build);
    }
    true
}
