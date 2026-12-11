use desktop_kit::{
    LinkButton, Theme,
    icons::{IconSymbol, icon, octicons},
    tokens::{Tokens, merge as metrics},
};
use desktop_state::{AppState, Banner, MessagePart, OperationDescription};
use gpui_kit::{
    AnyElement, App, IntoElement, ParentElement, RenderOnce, Rgba, Styled, Window, div,
};

use super::rebase::successful_rebase_message;
use crate::rich_text::{rich_text, strong, text};

#[derive(IntoElement)]
pub(super) struct BannerContent {
    banner: Banner,
}

pub(super) const fn content(banner: Banner) -> BannerContent {
    BannerContent { banner }
}

fn success_message(our_branch: &str, their_branch: Option<&str>) -> Vec<MessagePart> {
    match their_branch {
        Some(their_branch) => vec![
            text("Successfully merged "),
            strong(their_branch),
            text(" into "),
            strong(our_branch),
        ],
        None => vec![text("Successfully merged into "), strong(our_branch)],
    }
}

fn up_to_date_message(our_branch: &str, their_branch: Option<&str>) -> Vec<MessagePart> {
    match their_branch {
        Some(their_branch) => vec![
            strong(our_branch),
            text(" is already up to date with "),
            strong(their_branch),
        ],
        None => vec![strong(our_branch), text(" is already up to date")],
    }
}

fn conflicts_message(description: &OperationDescription) -> Vec<MessagePart> {
    let mut parts = vec![text(&format!(
        "Resolve conflicts to continue {} ",
        description.prefix
    ))];
    if let Some(branch) = &description.branch {
        parts.push(strong(branch));
    }
    parts.push(text("."));
    parts
}

pub(super) fn glyph(symbol: IconSymbol, color: Rgba, tokens: &Tokens) -> AnyElement {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .mr(tokens.spacing)
        .child(icon(symbol, metrics::BANNER_ICON_HEIGHT).text_color(color))
        .into_any_element()
}

pub(super) fn message(parts: &[MessagePart]) -> AnyElement {
    div()
        .min_w_0()
        .truncate()
        .child(rich_text(parts))
        .into_any_element()
}

fn view_conflicts() -> AnyElement {
    LinkButton::new("view-conflicts", "View conflicts")
        .on_click(|_event, _window, cx| {
            AppState::global(cx).update(cx, AppState::open_conflicts_from_banner);
        })
        .into_any_element()
}

pub(super) fn conflicts_row(parts: &[MessagePart], tokens: &Tokens) -> Vec<AnyElement> {
    vec![
        glyph(octicons::ALERT, tokens.color_conflicted, tokens),
        div()
            .flex()
            .flex_row()
            .items_center()
            .min_w_0()
            .gap(tokens.spacing_half)
            .child(message(parts))
            .child(view_conflicts())
            .into_any_element(),
    ]
}

fn rebase_success_row(
    target_branch: &str,
    base_branch: Option<&str>,
    tokens: &Tokens,
) -> Vec<AnyElement> {
    vec![
        glyph(octicons::CHECK_CIRCLE_FILL, tokens.color_new, tokens),
        message(&successful_rebase_message(target_branch, base_branch)),
    ]
}

impl RenderOnce for BannerContent {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = Theme::tokens(cx);
        let children = match &self.banner {
            Banner::SuccessfulMerge {
                our_branch,
                their_branch,
            } => vec![
                glyph(octicons::CHECK_CIRCLE_FILL, tokens.color_new, tokens),
                div()
                    .min_w_0()
                    .pr(tokens.spacing_half)
                    .child(message(&success_message(
                        our_branch,
                        their_branch.as_deref(),
                    )))
                    .into_any_element(),
            ],
            Banner::SuccessfulRebase {
                target_branch,
                base_branch,
            } => rebase_success_row(target_branch, base_branch.as_deref(), tokens),
            Banner::BranchAlreadyUpToDate {
                our_branch,
                their_branch,
            } => vec![
                glyph(octicons::CHECK, tokens.color_new, tokens),
                message(&up_to_date_message(our_branch, their_branch.as_deref())),
            ],
            Banner::MergeConflictsFound { our_branch } => conflicts_row(
                &[
                    text("Resolve conflicts and commit to merge into "),
                    strong(our_branch),
                    text("."),
                ],
                tokens,
            ),
            Banner::ConflictsFound(description) => {
                conflicts_row(&conflicts_message(description), tokens)
            }
            Banner::CherryPick(banner) => super::cherry_pick::children(banner, tokens),
            Banner::CommitsRewritten(rewrite) => super::rewrite::children(rewrite, tokens),
        };
        div()
            .flex()
            .flex_row()
            .items_center()
            .min_w_0()
            .children(children)
    }
}
