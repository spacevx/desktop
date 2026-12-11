use gpui_kit::{Pixels, Rgba, px};

use super::opaque;

pub const TITLE: &str = "GitHub Desktop";
pub const MINIMUM_WIDTH: Pixels = px(960.0);
pub const MINIMUM_HEIGHT: Pixels = px(660.0);

pub const TITLE_BAR_BORDER_COLOR: Rgba = opaque(0x00, 0x00, 0x00);
pub const APP_ICON_HEIGHT: u16 = 16;
pub const INACTIVE_OPACITY: f32 = 0.6;

pub const CONTROL_WIDTH: Pixels = px(45.0);
pub const CONTROL_GLYPH_HEIGHT: u16 = 10;
pub const CONTROL_COLOR: Rgba = opaque(0xa0, 0xa0, 0xa0);
pub const CONTROL_HOVER_COLOR: Rgba = opaque(0xff, 0xff, 0xff);
pub const CONTROL_HOVER_BACKGROUND_COLOR: Rgba = opaque(0x88, 0x88, 0x88);
pub const CONTROL_ACTIVE_BACKGROUND_COLOR: Rgba = opaque(0x66, 0x66, 0x66);
pub const CLOSE_HOVER_BACKGROUND_COLOR: Rgba = opaque(0xe8, 0x11, 0x23);
pub const CLOSE_ACTIVE_BACKGROUND_COLOR: Rgba = opaque(0xbf, 0x0f, 0x1d);
