use gpui_kit::{
    Hsla,
    base::{Scrollbar, ScrollbarHandle, ScrollbarMode},
};

use crate::tokens::{Tokens, layout};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ScrollbarVisibility {
    #[default]
    Always,
    WhileHovered,
}

pub fn scrollbar<H: ScrollbarHandle + Clone>(
    handle: &H,
    visibility: ScrollbarVisibility,
    tokens: &Tokens,
) -> Scrollbar {
    let resting = Hsla::from(tokens.scroll_bar_thumb_background_color);
    let active = Hsla::from(tokens.scroll_bar_thumb_background_color_active);
    let size = tokens.win32_scroll_bar_size;
    let mode = match visibility {
        ScrollbarVisibility::Always => ScrollbarMode::Always,
        ScrollbarVisibility::WhileHovered => ScrollbarMode::Hover,
    };
    Scrollbar::vertical(handle).mode(mode).styles(|styles| {
        styles
            .track(|track| track.width(size))
            .thumb(|thumb| {
                thumb
                    .bg(resting)
                    .width(size)
                    .inset(layout::SCROLLBAR_THUMB_INSET)
                    .radius(size)
            })
            .thumb_hover(|thumb| thumb.bg(active).inset(layout::SCROLLBAR_THUMB_HOVER_INSET))
            .thumb_active(|thumb| thumb.bg(active).inset(layout::SCROLLBAR_THUMB_HOVER_INSET))
    })
}
