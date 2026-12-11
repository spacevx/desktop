use desktop_models::Commit;
use desktop_state::{AppState, BranchPopup, Popup, RepositoryState, TargetCommit, one_line};
use desktop_win::context_menu::{self, Entry, MenuOwner};
use gpui_kit::{App, ClipboardItem, Entity, Window};

use super::{CommitAction, MenuEntry};

fn perform(
    action: CommitAction,
    commit: Commit,
    repository: &Entity<RepositoryState>,
    cx: &mut App,
) {
    let app_state = AppState::global(cx);
    match action {
        CommitAction::Copy(text) => cx.write_to_clipboard(ClipboardItem::new_string(text)),
        CommitAction::Open(url) => cx.open_url(&url),
        CommitAction::Amend(location) => app_state.update(cx, |state, cx| {
            state.request_amend_commit(repository, commit, location, cx);
        }),
        CommitAction::Undo => app_state.update(cx, |state, cx| {
            state.request_undo_commit(repository, commit, cx);
        }),
        CommitAction::Reset => app_state.update(cx, |state, cx| {
            state.request_reset_to_commit(repository, commit, cx);
        }),
        CommitAction::Checkout => app_state.update(cx, |state, cx| {
            state.request_checkout_commit(repository, one_line(&commit), cx);
        }),
        CommitAction::Revert => repository
            .update(cx, |repository, cx| repository.revert_commit(commit, cx))
            .detach(),
        CommitAction::CreateBranch => {
            let target = TargetCommit {
                sha: commit.sha,
                summary: commit.summary,
            };
            show_branch_popup(BranchPopup::create_branch_from_commit(target), cx);
        }
        CommitAction::CreateTag => show_branch_popup(BranchPopup::create_tag(commit.sha), cx),
        CommitAction::DeleteTag(name) => show_branch_popup(BranchPopup::DeleteTag { name }, cx),
        CommitAction::CherryPick => repository.update(cx, |repository, cx| {
            let commits = repository.selected_commits_to_cherry_pick();
            repository.start_cherry_pick_flow(commits, cx);
        }),
    }
}

fn show_branch_popup(popup: BranchPopup, cx: &mut App) {
    AppState::global(cx).update(cx, |state, cx| {
        state.show_popup(Popup::Branches(Box::new(popup)), cx);
    });
}

pub(super) fn show(
    entries: Vec<MenuEntry>,
    commit: Commit,
    repository: Entity<RepositoryState>,
    window: &Window,
    cx: &mut App,
) {
    let owner = match MenuOwner::of(window) {
        Ok(owner) => owner,
        Err(error) => {
            log::error!("cannot open the commit context menu: {error}");
            return;
        }
    };
    let native: Vec<Entry> = entries.iter().map(MenuEntry::native).collect();
    cx.spawn(async move |cx| {
        let chosen = match context_menu::show(owner, &native) {
            Ok(chosen) => chosen,
            Err(error) => {
                log::error!("cannot show the commit context menu: {error}");
                return;
            }
        };
        let action = chosen
            .and_then(|index| entries.into_iter().nth(index))
            .and_then(|entry| match entry {
                MenuEntry::Item { action, .. } => action,
                MenuEntry::Separator => None,
            });
        if let Some(action) = action {
            cx.update(|cx| perform(action, commit, &repository, cx));
        }
    })
    .detach();
}
