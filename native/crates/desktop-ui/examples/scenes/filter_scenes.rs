use desktop_state::{AppState, FileFilterOption, Popup, RepositoryState};
use gpui_kit::Context;

const MATCHING_TEXT: &str = "src";
const MISSING_TEXT: &str = "zzz";
const HIDING_TEXT: &str = "README";

fn filter(
    state: &AppState,
    text: &str,
    options: &[FileFilterOption],
    cx: &mut Context<'_, AppState>,
) {
    let Some(repository) = state.selected_repository().cloned() else {
        return;
    };
    repository.update(cx, |repository: &mut RepositoryState, cx| {
        repository.set_changes_filter_text(text, cx);
        for option in options {
            repository.toggle_changes_filter_option(*option, cx);
        }
    });
}

pub(crate) fn apply(name: &str, state: &mut AppState, cx: &mut Context<'_, AppState>) -> bool {
    match name {
        "filter-matches" => filter(state, MATCHING_TEXT, &[], cx),
        "filter-no-matches" => filter(state, MISSING_TEXT, &[FileFilterOption::ModifiedFiles], cx),
        "filter-options" => filter(state, "", &[FileFilterOption::IncludedInCommit], cx),
        "filter-hidden" => filter(state, HIDING_TEXT, &[], cx),
        "filter-confirm" => {
            filter(state, HIDING_TEXT, &[], cx);
            state.show_popup(Popup::ConfirmCommitFilteredChanges, cx);
        }
        "filter-off" => state.toggle_changes_filter(cx),
        _ => return false,
    }
    true
}
