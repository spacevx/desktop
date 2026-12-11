use desktop_kit::{
    illustrations::{self, illustration},
    tokens::{Tokens, diff as metrics, history as layout},
};
use gpui_kit::{AnyElement, Div, IntoElement, ParentElement, Pixels, SharedString, Styled, div};

const NO_HISTORY: &str = "No history";
const NO_COMMIT_SELECTED: &str = "No commit selected";
const NO_FILE_SELECTED: &str = "No file selected";
const NO_FILES_IN_COMMIT: &str = "No files in commit";
const NON_CONSECUTIVE_TITLE: &str =
    "Unable to display diff when multiple non-consecutive selected.";
const NON_CONSECUTIVE_INTRODUCTION: &str = "You can:";
const NON_CONSECUTIVE_SUGGESTIONS: [&str; 4] = [
    "Select a single commit or a range of consecutive commits to view a diff.",
    "Drag the commits to the branch menu to cherry-pick them.",
    "Drag the commits to squash or reorder them.",
    "Right click on multiple commits to see options.",
];
const BULLET: &str = "•";

pub(super) fn blank_slate(tokens: &Tokens) -> Div {
    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .min_w_0()
        .items_center()
        .justify_center()
        .overflow_hidden()
        .p(tokens.spacing)
        .bg(tokens.box_alt_background_color)
        .text_color(tokens.text_secondary_color)
}

fn image_width(available: Pixels) -> Pixels {
    (available * metrics::BLANKSLATE_IMAGE_WIDTH_FRACTION).clamp(
        metrics::BLANKSLATE_IMAGE_MINIMUM_WIDTH,
        metrics::BLANKSLATE_IMAGE_MAXIMUM_WIDTH,
    )
}

fn no_commit_image(available: Pixels) -> impl IntoElement {
    let image = illustrations::EMPTY_NO_COMMIT;
    let width = image_width(available);
    illustration(image)
        .w(width)
        .h(image.height_for_width(width))
}

pub(super) fn no_history(tokens: &Tokens) -> AnyElement {
    blank_slate(tokens).child(NO_HISTORY).into_any_element()
}

pub(super) fn no_commit_selected(available: Pixels, tokens: &Tokens) -> AnyElement {
    blank_slate(tokens)
        .child(no_commit_image(available))
        .child(NO_COMMIT_SELECTED)
        .into_any_element()
}

pub(super) fn no_file_selected(has_files: bool, tokens: &Tokens) -> AnyElement {
    let slate = blank_slate(tokens).pt(tokens.spacing);
    if has_files {
        slate.child(NO_FILE_SELECTED).into_any_element()
    } else {
        slate.into_any_element()
    }
}

pub(super) fn no_files_in_commit() -> AnyElement {
    div()
        .flex()
        .flex_1()
        .items_center()
        .justify_center()
        .child(NO_FILES_IN_COMMIT)
        .into_any_element()
}

fn suggestion(text: &'static str, tokens: &Tokens) -> Div {
    div()
        .flex()
        .flex_row()
        .pl(layout::MULTIPLE_COMMITS_LIST_INDENT - tokens.spacing)
        .child(div().flex_none().w(tokens.spacing).child(BULLET))
        .child(div().flex_1().child(SharedString::from(text)))
}

pub(super) fn non_consecutive_selection(available: Pixels, tokens: &Tokens) -> AnyElement {
    let paragraph = tokens.font_size * layout::PARAGRAPH_MARGIN_EMS;
    blank_slate(tokens)
        .child(no_commit_image(available))
        .child(
            div()
                .flex()
                .flex_col()
                .child(div().my(paragraph).child(NON_CONSECUTIVE_TITLE))
                .child(div().child(NON_CONSECUTIVE_INTRODUCTION))
                .child(
                    div().flex().flex_col().mb(paragraph).children(
                        NON_CONSECUTIVE_SUGGESTIONS
                            .into_iter()
                            .map(|text| suggestion(text, tokens)),
                    ),
                ),
        )
        .into_any_element()
}
