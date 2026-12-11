use std::time::SystemTime;

use desktop_kit::{
    Availability, Theme,
    icons::{IconSymbol, custom, octicons},
};
use desktop_state::{
    AppState, NetworkOperation, PushPullButtonState, PushPullDescription, PushPullIcon,
    PushPullInput, RepositoryHost, RepositoryState, last_fetched_text, push_pull_button_state,
    relative_time,
};
use gpui_kit::{App, Entity, ParentElement, SharedString};

use super::{
    ahead_behind::ahead_behind_badge,
    button::{IconMotion, TextOrder, ToolbarButton},
};

const fn icon_of(state: &PushPullButtonState) -> (IconSymbol, IconMotion) {
    match (state.icon(), state.progress()) {
        (PushPullIcon::Sync, Some(_)) => (custom::SYNC_CLOCKWISE, IconMotion::Spinning),
        (PushPullIcon::Sync, None) => (custom::SYNC_CLOCKWISE, IconMotion::Still),
        (PushPullIcon::Upload, _) => (octicons::UPLOAD, IconMotion::Still),
        (PushPullIcon::ArrowDown, _) => (octicons::ARROW_DOWN, IconMotion::Still),
        (PushPullIcon::ArrowUp, _) => (octicons::ARROW_UP, IconMotion::Still),
        (PushPullIcon::ForcePush, _) => (custom::FORCE_PUSH, IconMotion::Still),
    }
}

fn description(state: &PushPullButtonState, last_fetched: Option<SystemTime>) -> String {
    match state.description() {
        PushPullDescription::Text(text) => text,
        PushPullDescription::LastFetched => {
            let relative = last_fetched.map(|then| relative_time(then, SystemTime::now()).text);
            last_fetched_text(relative.as_deref())
        }
    }
}

pub(crate) fn push_pull_state(repository: &RepositoryState) -> PushPullButtonState {
    let host = match repository.repository().github_repository {
        Some(_) => RepositoryHost::GitHub,
        None => RepositoryHost::Other,
    };
    push_pull_button_state(&PushPullInput {
        tip: repository.tip(),
        remote: repository.current_remote(),
        ahead_behind: repository.ahead_behind(),
        activity: repository.network_activity(),
        host,
        force_push: repository.force_push_branch_state(),
        is_rebase_in_progress: repository.is_rebase_in_progress(),
    })
}

fn run(operation: NetworkOperation, repository: &Entity<RepositoryState>, cx: &mut App) {
    repository.update(cx, |repository, cx| match operation {
        NetworkOperation::Fetch => repository.fetch(cx),
        NetworkOperation::Pull => repository.pull(cx),
        NetworkOperation::Push => repository.push(cx),
    });
}

pub(crate) fn push_pull_button(repository: &Entity<RepositoryState>, cx: &App) -> ToolbarButton {
    let tokens = Theme::tokens(cx);
    let shown = repository.read(cx);
    let state = push_pull_state(shown);
    let description = description(&state, shown.last_fetched());
    let (symbol, motion) = icon_of(&state);
    let tooltip = state
        .tooltip()
        .map_or_else(|| description.clone(), str::to_owned);
    let operation = state.operation();
    let availability = match operation {
        Some(_) => Availability::Enabled,
        None => Availability::Disabled,
    };
    let badge = state
        .ahead_behind()
        .and_then(|counts| ahead_behind_badge(counts, tokens.toolbar_button_color, tokens));
    let button = ToolbarButton::new("push-pull-button", state.title())
        .description(description)
        .text_order(TextOrder::TitleFirst)
        .icon(symbol, motion)
        .tooltip(Some(SharedString::from(tooltip)))
        .availability(availability)
        .progress(state.progress())
        .children(badge);
    let is_force_push = state.is_force_push();
    match operation {
        Some(_) if is_force_push => {
            let repository = repository.clone();
            button.on_click(move |_event, _window, cx| {
                AppState::global(cx)
                    .update(cx, |state, cx| state.confirm_or_force_push(&repository, cx));
            })
        }
        Some(operation) => {
            let repository = repository.clone();
            button.on_click(move |_event, _window, cx| run(operation, &repository, cx))
        }
        None => button,
    }
}
