use gpui_kit::{Pixels, Rgba, px};

use super::translucent;

pub const ADD_AUTHOR_ICON_HEIGHT: u16 = 13;
pub const ACTION_SEPARATOR_WIDTH: Pixels = px(1.0);
pub const ACTION_SEPARATOR_INSET: Pixels = px(1.0);

pub const CHIP_BORDER_WIDTH: Pixels = px(1.0);
pub const CHIP_PADDING_X: Pixels = px(2.0);
pub const CHIP_PADDING_Y: Pixels = px(1.0);
pub const CHIP_MARGIN_X: Pixels = px(2.0);
pub const CHIP_REMOVE_ICON_HEIGHT: u16 = 16;
pub const CHIP_REMOVE_ICON_MARGIN_X: Pixels = px(3.0);
pub const CHIP_REMOVE_ICON_MARGIN_BOTTOM: Pixels = px(1.0);
pub const CHIP_STATE_ICON_HEIGHT: u16 = 9;
pub const CHIP_STATE_ICON_MARGIN_X: Pixels = px(3.0);
pub const CHIP_ERROR_ICON_PADDING_BOTTOM: Pixels = px(2.0);
pub const CHIP_ROW_GAP: Pixels = px(2.0);

pub const INPUT_CONTAINER_PADDING: Pixels = px(10.0);

pub const COMPLETION_ROW_HEIGHT: Pixels = px(29.0);
pub const COMPLETION_MAXIMUM_HEIGHT: Pixels = px(100.0);
pub const USER_COMPLETION_WIDTH: Pixels = px(220.0);
pub const USERNAME_DESCRIPTION_GAP: Pixels = px(2.0);
pub const COMPLETION_SHADOW_BLUR: Pixels = px(8.0);
pub const COMPLETION_SHADOW_COLOR: Rgba = translucent(0x00, 0x00, 0x00, 0.3);
pub const COMPLETION_PRIORITY: usize = 20;

pub const UNKNOWN_AUTHORS_MAXIMUM_LISTED: usize = 10;
pub const UNKNOWN_AUTHORS_LIST_MAXIMUM_HEIGHT: Pixels = px(175.0);
