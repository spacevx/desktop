use desktop_kit::{
    Avatar, TooltipDirection, TooltipExt,
    icons::{icon, octicons},
    style::{KitStyled, RingOffset},
    tokens::{Tokens, form, history as layout},
};
use gpui_kit::{
    Div, InteractiveElement, IntoElement, ParentElement, SharedString, Styled, base, div,
    prelude::FluentBuilder,
};

use super::{
    avatar_stack::avatar_stack,
    summary::{ClickHandler, Expansion, SingleCommit},
};

const COPY_LABEL: &str = "Copy the full SHA";
const COPIED_LABEL: &str = "Copied!";
const COPY_GROUP: &str = "copy-sha";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum CopyState {
    #[default]
    Idle,
    Copied,
}

pub(super) struct MetaHandlers {
    pub(super) copy: CopyState,
    pub(super) on_copy: ClickHandler,
}

fn item(expansion: Expansion, tokens: &Tokens) -> Div {
    let item = div().flex().flex_row().text_size(tokens.font_size_sm);
    match expansion {
        Expansion::Collapsed => item.items_center().mr(tokens.spacing),
        Expansion::Expanded => item.mb(tokens.spacing_half),
    }
}

fn authors(commit: &SingleCommit, expansion: Expansion, tokens: &Tokens) -> Div {
    match expansion {
        Expansion::Collapsed => item(expansion, tokens)
            .child(avatar_stack(&commit.authors))
            .child(commit.attribution.clone()),
        Expansion::Expanded => {
            item(expansion, tokens)
                .flex_col()
                .children(commit.authors.iter().map(|author| {
                    div()
                        .flex()
                        .flex_row()
                        .mb(layout::AUTHOR_ROW_GAP)
                        .child(
                            div()
                                .flex_none()
                                .mr(layout::AUTHOR_AVATAR_GAP)
                                .child(Avatar::new().size(layout::AVATAR_SIZE)),
                        )
                        .child(div().min_w_0().child(SharedString::from(author.expanded())))
                }))
        }
    }
}

fn copy_button(handlers: MetaHandlers, tokens: &'static Tokens) -> impl IntoElement {
    let (symbol, tooltip) = match handlers.copy {
        CopyState::Idle => (octicons::COPY, COPY_LABEL),
        CopyState::Copied => (octicons::CHECK, COPIED_LABEL),
    };
    let on_copy = handlers.on_copy;
    div()
        .id("copy-sha-frame")
        .flex_none()
        .ml(tokens.spacing_half)
        .child(
            base::Button::new("copy-sha")
                .accessibility_label(COPY_LABEL)
                .flex()
                .items_center()
                .min_w(layout::COPY_BUTTON_MINIMUM_WIDTH)
                .focus_visible(|style| {
                    style.focus_ring(
                        tokens,
                        RingOffset::Outside(form::BUTTON_FOCUS_RING_OFFSET),
                        tokens.background_color,
                    )
                })
                .group(COPY_GROUP)
                .on_click(move |event, window, cx| on_copy(event, window, cx))
                .child(
                    icon(symbol, layout::COPY_ICON_HEIGHT)
                        .text_color(tokens.text_color)
                        .group_hover(COPY_GROUP, |style| {
                            style.text_color(tokens.text_secondary_color)
                        }),
                ),
        )
        .with_tooltip(tooltip, TooltipDirection::South)
}

fn commit_ref(
    commit: &SingleCommit,
    expansion: Expansion,
    handlers: MetaHandlers,
    tokens: &'static Tokens,
) -> Div {
    let sha = match expansion {
        Expansion::Collapsed => commit.short_sha.clone(),
        Expansion::Expanded => commit.sha.clone(),
    };
    item(expansion, tokens)
        .items_center()
        .child(icon(octicons::GIT_COMMIT, layout::META_ICON_HEIGHT).text_color(tokens.text_color))
        .child(div().min_w_0().pl(tokens.spacing_half).child(sha))
        .child(copy_button(handlers, tokens))
}

fn lines_changed(commit: &SingleCommit, expansion: Expansion, tokens: &Tokens) -> Option<Div> {
    if commit.lines_added == 0 && commit.lines_deleted == 0 {
        return None;
    }
    let (added, deleted) = match expansion {
        Expansion::Collapsed => (
            format!("+{}", commit.lines_added),
            format!("-{}", commit.lines_deleted),
        ),
        Expansion::Expanded => (
            format!("{} added lines", commit.lines_added),
            format!("{} removed lines", commit.lines_deleted),
        ),
    };
    let is_expanded = expansion == Expansion::Expanded;
    Some(
        item(expansion, tokens)
            .when(is_expanded, |item| {
                item.child(
                    icon(octicons::DIFF, layout::META_ICON_HEIGHT).text_color(tokens.text_color),
                )
            })
            .child(
                div()
                    .pr(tokens.spacing_half)
                    .when(is_expanded, |lines| lines.pl(tokens.spacing_half))
                    .text_color(tokens.color_new)
                    .child(added),
            )
            .child(
                div()
                    .pr(tokens.spacing_half)
                    .text_color(tokens.color_deleted)
                    .child(deleted),
            ),
    )
}

fn tags(commit: &SingleCommit, expansion: Expansion, tokens: &Tokens) -> Option<Div> {
    let tags = commit.tags.clone()?;
    let text = div().min_w_0().child(tags);
    let text = match expansion {
        Expansion::Collapsed => text.truncate(),
        Expansion::Expanded => text,
    };
    Some(
        item(expansion, tokens)
            .flex_shrink(1.0)
            .min_w_0()
            .child(
                icon(octicons::TAG, layout::META_ICON_HEIGHT)
                    .text_color(tokens.text_color)
                    .flex_none()
                    .mr(tokens.spacing_half),
            )
            .child(text),
    )
}

pub(super) fn meta(
    commit: &SingleCommit,
    expansion: Expansion,
    handlers: MetaHandlers,
    tokens: &'static Tokens,
) -> impl IntoElement {
    let container = match expansion {
        Expansion::Collapsed => div().flex().flex_row().flex_wrap(),
        Expansion::Expanded => div().flex().flex_col(),
    };
    container
        .flex_none()
        .child(authors(commit, expansion, tokens))
        .child(commit_ref(commit, expansion, handlers, tokens))
        .children(lines_changed(commit, expansion, tokens))
        .children(tags(commit, expansion, tokens))
}
