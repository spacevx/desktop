use desktop_kit::tokens::{Tokens, typography};
use desktop_state::{BranchComparison, ComparisonMode};
use gpui_kit::{AnyElement, Div, IntoElement, ParentElement, SharedString, Styled, div};

use super::blank_slates::blank_slate;

struct Sentence {
    before: &'static str,
    after: &'static str,
}

const AHEAD: Sentence = Sentence {
    before: "The compared",
    after: "is up to date with your branch",
};
const BEHIND: Sentence = Sentence {
    before: "Your branch is up to date with the compared",
    after: "",
};
const REFERENCE_LEAD: &str = "branch (";
const REFERENCE_CLOSE: &str = ")";

fn words(text: &'static str) -> impl Iterator<Item = SharedString> {
    text.split_whitespace().map(SharedString::new_static)
}

fn reference(name: &str, tokens: &Tokens) -> Div {
    div()
        .flex()
        .flex_row()
        .items_center()
        .child(REFERENCE_LEAD)
        .child(
            div()
                .min_w_0()
                .px(tokens.path_segment_padding)
                .rounded(tokens.border_radius)
                .bg(tokens.path_segment_background)
                .font_family(typography::MONOSPACE_FAMILY)
                .child(SharedString::from(name.to_owned())),
        )
        .child(REFERENCE_CLOSE)
}

pub(super) fn up_to_date(comparison: &BranchComparison, tokens: &Tokens) -> AnyElement {
    let sentence = match comparison.mode {
        ComparisonMode::Ahead => AHEAD,
        ComparisonMode::Behind => BEHIND,
    };
    let paragraph = div()
        .flex()
        .flex_row()
        .flex_wrap()
        .items_center()
        .justify_center()
        .gap_x(tokens.spacing_third)
        .children(words(sentence.before))
        .child(reference(comparison.branch.name.as_str(), tokens))
        .children(words(sentence.after));
    blank_slate(tokens).child(paragraph).into_any_element()
}
