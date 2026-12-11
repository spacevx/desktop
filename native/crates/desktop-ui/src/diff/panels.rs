use std::path::{Path, PathBuf};

use desktop_kit::{
    Availability, Button, LinkButton,
    icons::{icon, octicons},
    illustrations::{self, illustration},
    tokens::{Tokens, diff as metrics},
};
use desktop_state::EmptyDiffMessage;
use gpui_kit::{
    AnyElement, App, ClickEvent, Div, IntoElement, ParentElement, Pixels, SharedString, Styled,
    Window, div, prelude::FluentBuilder,
};

use super::loading::LoadingState;

const GIT_PATH_SEPARATOR: char = '/';
const BINARY_MESSAGE: &str = "This binary file has changed.";
const REVEAL_LABEL: &str = "Show in Explorer";
const TOO_LARGE_MESSAGE: &str = "The diff is too large to be displayed by default.";
const TOO_LARGE_HINT: &str =
    "You can try to show it anyway, but performance may be negatively impacted.";
const SHOW_DIFF_LABEL: &str = "Show diff";
const UNRENDERABLE_MESSAGE: &str = "The diff is too large to be displayed.";

fn centered_panel(tokens: &Tokens) -> Div {
    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .items_center()
        .justify_center()
        .pt(tokens.spacing)
}

pub(super) fn empty_diff(message: EmptyDiffMessage, tokens: &Tokens) -> AnyElement {
    let has_alert = match message {
        EmptyDiffMessage::RenamedWithChanges => true,
        EmptyDiffMessage::EmptyFile
        | EmptyDiffMessage::RenamedWithoutChanges
        | EmptyDiffMessage::ManualConflict
        | EmptyDiffMessage::NoContentChanges => false,
    };
    centered_panel(tokens)
        .when(has_alert, |panel| {
            panel.child(icon(octicons::ALERT, metrics::STATUS_ICON_HEIGHT))
        })
        .child(message.text())
        .into_any_element()
}

pub(super) fn absolute_path(repository: &Path, relative: &str) -> PathBuf {
    let mut path = repository.to_path_buf();
    path.extend(relative.split(GIT_PATH_SEPARATOR));
    path
}

pub(super) fn binary(
    on_reveal: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    loading: LoadingState,
    tokens: &Tokens,
) -> AnyElement {
    let availability = match loading {
        LoadingState::Idle => Availability::Enabled,
        LoadingState::Loading | LoadingState::Slow => Availability::Disabled,
    };
    let line = || div().flex_none().pt(tokens.spacing).pb(tokens.spacing_half);
    centered_panel(tokens)
        .child(line().child(BINARY_MESSAGE))
        .child(
            line().child(
                LinkButton::new("diff-binary-reveal", REVEAL_LABEL)
                    .availability(availability)
                    .on_click(on_reveal),
            ),
        )
        .into_any_element()
}

fn large_diff_panel(tokens: &Tokens) -> Div {
    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .items_center()
        .m(tokens.spacing_double)
        .pt(tokens.spacing)
}

pub(super) fn too_large(
    on_show: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    tokens: &Tokens,
) -> AnyElement {
    let image = illustrations::UFO_ALERT;
    let height = metrics::LARGE_DIFF_IMAGE_MAXIMUM_HEIGHT;
    large_diff_panel(tokens)
        .child(
            illustration(image)
                .w(image.width_for_height(height))
                .h(height),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .my(tokens.spacing)
                .child(TOO_LARGE_MESSAGE)
                .child(TOO_LARGE_HINT),
        )
        .child(Button::new("diff-show-large", SHOW_DIFF_LABEL).on_click(on_show))
        .into_any_element()
}

pub(super) fn unrenderable(tokens: &Tokens) -> AnyElement {
    large_diff_panel(tokens)
        .child(illustration(illustrations::UFO_ALERT))
        .child(
            div()
                .my(tokens.font_size * metrics::PARAGRAPH_MARGIN_EMS)
                .child(UNRENDERABLE_MESSAGE),
        )
        .into_any_element()
}

pub(super) fn multiple_selection_image_width(available: Pixels) -> Pixels {
    (available * metrics::BLANKSLATE_IMAGE_WIDTH_FRACTION).clamp(
        metrics::BLANKSLATE_IMAGE_MINIMUM_WIDTH,
        metrics::BLANKSLATE_IMAGE_MAXIMUM_WIDTH,
    )
}

pub(super) fn multiple_selection_label(count: usize) -> SharedString {
    format!("{count} files selected").into()
}

pub(super) fn multiple_selection(
    label: SharedString,
    available: Pixels,
    tokens: &Tokens,
) -> AnyElement {
    let image = illustrations::MULTIPLE_FILES_SELECTED;
    let width = multiple_selection_image_width(available);
    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .items_center()
        .justify_center()
        .overflow_hidden()
        .p(tokens.spacing)
        .gap(tokens.spacing)
        .bg(tokens.box_alt_background_color)
        .text_color(tokens.text_secondary_color)
        .child(
            illustration(image)
                .w(width)
                .h(image.height_for_width(width)),
        )
        .child(div().flex_none().child(label))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use gpui_kit::px;

    use super::{absolute_path, multiple_selection_image_width, multiple_selection_label};

    #[test]
    fn joins_a_git_path_with_native_separators() {
        let path = absolute_path(Path::new(r"C:\repo"), "assets/images/logo.png");
        assert_eq!(
            path,
            Path::new(r"C:\repo")
                .join("assets")
                .join("images")
                .join("logo.png")
        );
        assert!(!path.to_string_lossy().contains('/'));
    }

    #[test]
    fn counts_the_selected_files() {
        assert_eq!(multiple_selection_label(3).as_ref(), "3 files selected");
    }

    #[test]
    fn keeps_the_illustration_between_its_bounds() {
        assert_eq!(multiple_selection_image_width(px(500.0)), px(400.0));
        assert_eq!(multiple_selection_image_width(px(1000.0)), px(500.0));
        assert_eq!(multiple_selection_image_width(px(2400.0)), px(800.0));
    }
}
