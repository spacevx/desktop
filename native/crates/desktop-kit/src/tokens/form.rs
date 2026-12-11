use gpui_kit::{Pixels, Rgba, px};

use super::opaque;

pub const DISABLED_OPACITY: f32 = 0.6;
pub const SMALL_BUTTON_HEIGHT: Pixels = px(21.0);
pub const FOCUS_RING_WIDTH: Pixels = px(2.0);
pub const BUTTON_FOCUS_RING_OFFSET: Pixels = px(4.0);
pub const CONTROL_FOCUS_RING_OFFSET: Pixels = px(2.0);
pub const CONTROL_SIZE: Pixels = px(13.0);
pub const CHECKBOX_RADIUS: Pixels = px(2.0);
pub const CHECKBOX_MARK_HEIGHT: u16 = 11;
pub const RADIO_DOT_SIZE: Pixels = px(7.0);
pub const TEXT_AREA_MINIMUM_HEIGHT: Pixels = px(100.0);
pub const LINE_HEIGHT: f32 = 1.5;
pub const SELECT_TEXT_INSET: Pixels = px(4.0);
pub const SELECT_ARROW_INSET: Pixels = px(4.0);
pub const SELECT_ARROW_HEIGHT: u16 = 12;
pub const SELECT_OPTION_HEIGHT: Pixels = px(18.0);
pub const SELECT_POPUP_MAXIMUM_HEIGHT: Pixels = px(360.0);
pub const SELECT_HIGHLIGHT_BACKGROUND_COLOR: Rgba = opaque(0x00, 0x78, 0xd7);
pub const SELECT_HIGHLIGHT_TEXT_COLOR: Rgba = opaque(0xff, 0xff, 0xff);

#[derive(Debug)]
pub struct ControlPalette {
    pub background: Rgba,
    pub border: Rgba,
    pub hover_border: Rgba,
    pub mark: Rgba,
}

pub const LIGHT_CONTROLS: ControlPalette = ControlPalette {
    background: opaque(0xff, 0xff, 0xff),
    border: opaque(0x76, 0x76, 0x76),
    hover_border: opaque(0x4f, 0x4f, 0x4f),
    mark: opaque(0xff, 0xff, 0xff),
};

pub const DARK_CONTROLS: ControlPalette = ControlPalette {
    background: opaque(0x3b, 0x3b, 0x3b),
    border: opaque(0x85, 0x85, 0x85),
    hover_border: opaque(0xac, 0xac, 0xac),
    mark: opaque(0x3b, 0x3b, 0x3b),
};
