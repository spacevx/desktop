use desktop_kit::{
    icons::{IconSymbol, icon, octicons},
    tokens::{Tokens, merge as metrics},
};
use desktop_state::{MergePreview, MessagePart, PreviewStatus, RebasePreview};
use gpui_kit::{IntoElement, ParentElement, Rgba, Styled, div};

use crate::rich_text::rich_text_with_strong_color;

const fn status_icon(status: PreviewStatus, tokens: &Tokens) -> (IconSymbol, Rgba) {
    match status {
        PreviewStatus::Loading => (octicons::DOT_FILL, metrics::MERGE_STATUS_LOADING_COLOR),
        PreviewStatus::Conflicts => (octicons::ALERT, tokens.color_conflicted),
        PreviewStatus::Invalid => (octicons::X, metrics::MERGE_STATUS_INVALID_COLOR),
        PreviewStatus::Clean => (octicons::CHECK, metrics::MERGE_STATUS_CLEAN_COLOR),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum BranchPreview {
    Merge(MergePreview),
    Rebase(RebasePreview),
}

impl BranchPreview {
    fn status(&self) -> PreviewStatus {
        match self {
            Self::Merge(preview) => preview.status(),
            Self::Rebase(preview) => preview.status(),
        }
    }

    fn message(&self, branch: &str, current: &str) -> Vec<MessagePart> {
        match self {
            Self::Merge(preview) => preview.message(branch, current),
            Self::Rebase(preview) => preview.message(branch, current),
        }
    }
}

pub(super) fn branch_preview(
    preview: &BranchPreview,
    branch: &str,
    current: &str,
    tokens: &Tokens,
) -> impl IntoElement + use<> {
    let (symbol, color) = status_icon(preview.status(), tokens);
    let strong_color = tokens.text_color;
    div()
        .flex()
        .flex_row()
        .items_center()
        .mt(tokens.spacing_half)
        .mb(tokens.spacing)
        .child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .h(metrics::MERGE_STATUS_ICON_CONTAINER_HEIGHT)
                .mr(tokens.spacing_half)
                .child(icon(symbol, metrics::MERGE_STATUS_ICON_HEIGHT).text_color(color)),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_color(tokens.text_secondary_color)
                .child(rich_text_with_strong_color(
                    &preview.message(branch, current),
                    strong_color,
                )),
        )
}
