use std::time::Duration;

use gpui_kit::{Pixels, Rgba, px};

use super::opaque;

pub const TAB_BAR_WIDTH: Pixels = px(350.0);
pub const HEADER_PADDING_BOTTOM: Pixels = px(10.0);
pub const IMAGE_BORDER_WIDTH: Pixels = px(1.0);
pub const TWO_UP_MINIMUM_CAPPED_WIDTH: f32 = 200.0;

pub const CHECKERBOARD_SQUARE: Pixels = px(10.0);
pub const CHECKERBOARD_LIGHT: Rgba = opaque(0xff, 0xff, 0xff);
pub const CHECKERBOARD_DARK: Rgba = opaque(0xf9, 0xf9, 0xf9);

pub const SLIDER_MINIMUM: f32 = 0.0;
pub const SLIDER_MAXIMUM: f32 = 100.0;
pub const SLIDER_STEP: f32 = 0.1;
pub const SWIPE_INITIAL_PERCENTAGE: f32 = 0.0;
pub const ONION_SKIN_INITIAL_CROSSFADE: f32 = 1.0;
pub const SWIPE_SLIDER_OVERFLOW: Pixels = px(14.0);
pub const ONION_SKIN_SLIDER_WIDTH_FRACTION: f32 = 0.5;

pub const SLIDER_THUMB_SIZE: Pixels = px(16.0);
pub const SLIDER_MARGIN: Pixels = px(2.0);
pub const SLIDER_TRACK_THICKNESS: Pixels = px(8.0);
pub const SLIDER_TRACK_INSET: Pixels = px(1.0);
pub const SLIDER_BORDER_WIDTH: Pixels = px(1.0);
pub const SLIDER_TRACK_COLOR: Rgba = opaque(0xef, 0xef, 0xef);
pub const SLIDER_BORDER_COLOR: Rgba = opaque(0x76, 0x76, 0x76);
pub const SLIDER_HOVER_BORDER_COLOR: Rgba = opaque(0x4f, 0x4f, 0x4f);
pub const SLIDER_HOVER_LIGHTNESS_ADJUSTMENT: f32 = 0.11;

pub const SUBMODULE_ITEM_GAP_EMS: f32 = 0.25;
pub const SUBMODULE_ITEM_MARGIN_BOTTOM_EMS: f32 = 1.0;
pub const SUBMODULE_ICON_MARGIN_TOP_EMS: f32 = 0.2;
pub const SUBMODULE_ICON_HEIGHT: u16 = 16;
pub const COPY_ICON_HEIGHT: u16 = 24;
pub const COPY_BUTTON_MINIMUM_WIDTH: Pixels = px(16.0);
pub const COPIED_DURATION: Duration = Duration::from_secs(2);
