use desktop_kit::{
    scroll::{ScrollbarVisibility, scrollbar},
    tokens::{Tokens, merge as metrics, typography},
};
use gpui_kit::{
    InteractiveElement, IntoElement, ParentElement, ScrollHandle, SharedString,
    StatefulInteractiveElement, Styled, div,
};

pub(super) fn file_list(
    id: &'static str,
    files: Vec<SharedString>,
    scroll: &ScrollHandle,
    tokens: &Tokens,
) -> impl IntoElement + use<> {
    div()
        .relative()
        .min_w_0()
        .child(
            div()
                .id(id)
                .flex()
                .flex_col()
                .max_h(metrics::FILE_LIST_MAXIMUM_HEIGHT)
                .overflow_y_scroll()
                .track_scroll(scroll)
                .font_family(typography::MONOSPACE_FAMILY)
                .children(files.into_iter().map(|file| div().min_w_0().child(file))),
        )
        .child(scrollbar(scroll, ScrollbarVisibility::Always, tokens))
}
