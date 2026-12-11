use std::rc::Rc;

use desktop_git::MergeMethod;
use desktop_kit::{
    Availability, Theme,
    icons::{IconSymbol, icon, octicons},
    tokens::{Tokens, merge as metrics},
};
use desktop_state::{
    AppState, ComparisonMode, MergePreview, PreviewStatus, RepositoryState,
    comparison_merge_message,
};
use gpui_kit::{
    Context, Div, Entity, IntoElement, ParentElement, Render, Rgba, Styled, Subscription, Window,
    div, px,
};

use crate::{
    multi_commit_operation::{MergeButton, MergeOption, OptionsPopover},
    rich_text::rich_text_with_strong_color,
};

pub(super) struct MergeCallToAction {
    repository: Entity<RepositoryState>,
    option: MergeOption,
    options: OptionsPopover,
    _subscription: Subscription,
}

const fn status_icon(status: PreviewStatus, tokens: &Tokens) -> (IconSymbol, Rgba) {
    match status {
        PreviewStatus::Loading => (octicons::DOT_FILL, metrics::MERGE_STATUS_LOADING_COLOR),
        PreviewStatus::Conflicts => (octicons::ALERT, tokens.color_conflicted),
        PreviewStatus::Invalid => (octicons::X, metrics::MERGE_STATUS_INVALID_COLOR),
        PreviewStatus::Clean => (octicons::CHECK, metrics::MERGE_STATUS_CLEAN_COLOR),
    }
}

fn merge_status(
    status: MergePreview,
    method: MergeMethod,
    branch: &str,
    current: &str,
    tokens: &Tokens,
) -> Div {
    let (symbol, color) = status_icon(status.status(), tokens);
    let message = comparison_merge_message(status, method, branch, current).map(|parts| {
        div()
            .pb(tokens.spacing)
            .text_center()
            .text_color(tokens.text_secondary_color)
            .child(rich_text_with_strong_color(&parts, tokens.text_color))
    });
    div()
        .flex()
        .flex_col()
        .child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .h(metrics::MERGE_STATUS_ICON_CONTAINER_HEIGHT)
                .child(icon(symbol, metrics::MERGE_STATUS_ICON_HEIGHT).text_color(color)),
        )
        .children(message)
}

const fn availability(is_enabled: bool) -> Availability {
    if is_enabled {
        Availability::Enabled
    } else {
        Availability::Disabled
    }
}

impl MergeCallToAction {
    pub(super) fn new(repository: Entity<RepositoryState>, cx: &mut Context<'_, Self>) -> Self {
        Self {
            _subscription: cx.observe(&repository, |_, _, cx| cx.notify()),
            repository,
            option: MergeOption::Merge(MergeMethod::MergeCommit),
            options: OptionsPopover::Closed,
        }
    }

    fn merge_button(&self, is_enabled: bool, cx: &Context<'_, Self>) -> MergeButton {
        let tokens = Theme::tokens(cx);
        let sidebar = px(AppState::global(cx).read(cx).sidebar_width());
        let options_width = sidebar - tokens.spacing * 2.0 - tokens.base_border.width;
        let start = cx.weak_entity();
        let on_option = start.clone();
        let on_options = start.clone();
        MergeButton {
            checked: self.option,
            availability: availability(is_enabled),
            tooltip: None,
            options: self.options,
            options_width,
            on_start: Rc::new(move |_window, cx| {
                start.update(cx, Self::start).ok();
            }),
            on_option: Rc::new(move |option, _window, cx| {
                on_option
                    .update(cx, |this, cx| {
                        this.option = option;
                        this.options = OptionsPopover::Closed;
                        cx.notify();
                    })
                    .ok();
            }),
            on_options: Rc::new(move |options, _window, cx| {
                on_options
                    .update(cx, |this, cx| {
                        this.options = options;
                        cx.notify();
                    })
                    .ok();
            }),
        }
    }

    fn start(&mut self, cx: &mut Context<'_, Self>) {
        let option = self.option;
        self.repository.update(cx, |repository, cx| match option {
            MergeOption::Merge(method) => repository.merge_compared_branch(method, cx),
            MergeOption::Rebase => repository.rebase_compared_branch(cx),
        });
    }
}

fn call_to_action(tokens: &Tokens) -> Div {
    div()
        .flex()
        .flex_col()
        .flex_none()
        .border_t(tokens.base_border.width)
        .border_color(tokens.base_border.color)
        .p(tokens.spacing)
        .text_size(tokens.font_size_sm)
}

impl Render for MergeCallToAction {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let tokens = Theme::tokens(cx);
        let state = self.repository.read(cx);
        let compare = state.compare();
        let (Some(comparison), Some(current)) = (compare.form.comparison(), state.tip().branch())
        else {
            return div();
        };
        let behind = comparison.ahead_behind.behind;
        let status = compare.merge_status;
        let is_invalid = status.is_some_and(|status| status.status() == PreviewStatus::Invalid);
        let method = match self.option {
            MergeOption::Merge(method) => Some(method),
            MergeOption::Rebase => None,
        };
        let details = status
            .filter(|_| behind > 0)
            .zip(method)
            .map(|(status, method)| {
                merge_status(
                    status,
                    method,
                    comparison.branch.name.as_str(),
                    current.name.as_str(),
                    tokens,
                )
            });
        let button = self.merge_button(behind > 0 && !is_invalid, cx);
        call_to_action(tokens).children(details).child(button)
    }
}

pub(super) fn is_shown(repository: &RepositoryState) -> bool {
    let is_behind = repository
        .compare()
        .form
        .comparison()
        .is_some_and(|comparison| comparison.mode == ComparisonMode::Behind);
    is_behind && repository.tip().branch().is_some()
}
