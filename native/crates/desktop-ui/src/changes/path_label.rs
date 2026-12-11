use std::ops::Range;

use desktop_kit::{
    TooltipDirection, TooltipExt,
    icons::{icon, octicons},
    tokens::{Tokens, changes as layout},
};
use desktop_state::{PathHighlights, PathText, fit_path_text, path_highlights};
use gpui_kit::{
    AnyElement, FontWeight, HighlightStyle, InteractiveElement, IntoElement, ParentElement, Pixels,
    Rgba, SharedString, Styled, StyledText, Window, div, prelude::FluentBuilder,
};

const PATH_SEGMENT_ID: &str = "path-text";
const RENAME_SEGMENT_COUNT: f32 = 2.0;

pub(crate) struct PathLabel<'a> {
    pub(crate) path: &'a str,
    pub(crate) old_path: Option<&'a str>,
    pub(crate) available_width: Pixels,
    pub(crate) directory_color: Rgba,
    pub(crate) text_color: Rgba,
    pub(crate) matches: &'a [Range<usize>],
}

struct Segment<'a> {
    index: usize,
    path: &'a str,
    available_width: Pixels,
    matches: &'a [Range<usize>],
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

fn highlighted(text: String, ranges: Vec<Range<usize>>, tokens: &Tokens) -> StyledText {
    let mark = HighlightStyle {
        font_weight: Some(FontWeight::BOLD),
        color: Some(tokens.text_color.into()),
        ..HighlightStyle::default()
    };
    StyledText::new(text).with_highlights(ranges.into_iter().map(|range| (range, mark)))
}

fn segment(
    segment: &Segment<'_>,
    directory_color: Rgba,
    tokens: &Tokens,
    window: &Window,
) -> AnyElement {
    let text = fit_path_text(segment.path, f32::from(segment.available_width), |text| {
        measured_width(text, window)
    });
    let PathHighlights {
        directory: directory_matches,
        file: file_matches,
    } = path_highlights(segment.path, &text, segment.matches);
    let PathText {
        directory,
        file,
        is_truncated,
    } = text;
    let full_path = desktop_state::normalize_path(segment.path);
    div()
        .id((PATH_SEGMENT_ID, segment.index))
        .flex()
        .flex_row()
        .min_w_0()
        .overflow_hidden()
        .whitespace_nowrap()
        .when(!directory.is_empty(), |row| {
            row.child(
                div()
                    .flex_none()
                    .text_color(directory_color)
                    .child(highlighted(directory, directory_matches, tokens)),
            )
        })
        .child(
            div()
                .flex_none()
                .child(highlighted(file, file_matches, tokens)),
        )
        .when(is_truncated, |row| {
            row.with_tooltip(full_path, TooltipDirection::South)
        })
        .into_any_element()
}

impl PathLabel<'_> {
    pub(crate) fn render(&self, tokens: &Tokens, window: &Window) -> impl IntoElement + use<> {
        let label = div()
            .flex()
            .flex_row()
            .flex_1()
            .items_center()
            .min_w_0()
            .mr(tokens.spacing_half);
        let Some(old_path) = self.old_path else {
            let only = Segment {
                index: 0,
                path: self.path,
                available_width: self.available_width,
                matches: self.matches,
            };
            return label.child(segment(&only, self.directory_color, tokens, window));
        };
        let width = self.available_width / RENAME_SEGMENT_COUNT - layout::RENAME_ARROW_PADDING;
        let old = Segment {
            index: 0,
            path: old_path,
            available_width: width,
            matches: &[],
        };
        let new = Segment {
            index: 1,
            path: self.path,
            available_width: width,
            matches: self.matches,
        };
        label
            .child(segment(&old, self.directory_color, tokens, window))
            .child(
                icon(octicons::ARROW_RIGHT, layout::RENAME_ARROW_HEIGHT)
                    .mx(tokens.spacing_half)
                    .text_color(self.text_color),
            )
            .child(segment(&new, self.directory_color, tokens, window))
    }
}
