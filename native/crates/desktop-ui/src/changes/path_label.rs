use desktop_kit::{
    TooltipDirection, TooltipExt,
    icons::{icon, octicons},
    tokens::{Tokens, changes as layout},
};
use desktop_state::{PathText, fit_path_text};
use gpui_kit::{
    AnyElement, InteractiveElement, IntoElement, ParentElement, Pixels, Rgba, SharedString, Styled,
    Window, div, prelude::FluentBuilder,
};

const PATH_SEGMENT_ID: &str = "path-text";
const RENAME_SEGMENT_COUNT: f32 = 2.0;

pub(super) struct PathLabel<'a> {
    pub(super) path: &'a str,
    pub(super) old_path: Option<&'a str>,
    pub(super) available_width: Pixels,
    pub(super) directory_color: Rgba,
    pub(super) text_color: Rgba,
}

fn measured_width(text: &str, window: &Window) -> f32 {
    if text.is_empty() {
        return 0.0;
    }
    let style = window.text_style();
    let font_size = style.font_size.to_pixels(window.rem_size());
    let line = window.text_system().shape_line(
        SharedString::from(text.to_owned()),
        font_size,
        &[style.to_run(text.len())],
        None,
    );
    f32::from(line.width)
}

fn segment(
    index: usize,
    path: &str,
    available_width: Pixels,
    directory_color: Rgba,
    window: &Window,
) -> AnyElement {
    let text = fit_path_text(path, f32::from(available_width), |text| {
        measured_width(text, window)
    });
    let PathText {
        directory,
        file,
        is_truncated,
    } = text;
    let full_path = desktop_state::normalize_path(path);
    div()
        .id((PATH_SEGMENT_ID, index))
        .flex()
        .flex_row()
        .min_w_0()
        .overflow_hidden()
        .whitespace_nowrap()
        .when(!directory.is_empty(), |segment| {
            segment.child(
                div()
                    .flex_none()
                    .text_color(directory_color)
                    .child(directory),
            )
        })
        .child(div().flex_none().child(file))
        .when(is_truncated, |segment| {
            segment.with_tooltip(full_path, TooltipDirection::South)
        })
        .into_any_element()
}

impl PathLabel<'_> {
    pub(super) fn render(&self, tokens: &Tokens, window: &Window) -> impl IntoElement + use<> {
        let label = div()
            .flex()
            .flex_row()
            .flex_1()
            .items_center()
            .min_w_0()
            .mr(tokens.spacing_half);
        let Some(old_path) = self.old_path else {
            return label.child(segment(
                0,
                self.path,
                self.available_width,
                self.directory_color,
                window,
            ));
        };
        let width = self.available_width / RENAME_SEGMENT_COUNT - layout::RENAME_ARROW_PADDING;
        label
            .child(segment(0, old_path, width, self.directory_color, window))
            .child(
                icon(octicons::ARROW_RIGHT, layout::RENAME_ARROW_HEIGHT)
                    .mx(tokens.spacing_half)
                    .text_color(self.text_color),
            )
            .child(segment(1, self.path, width, self.directory_color, window))
    }
}
