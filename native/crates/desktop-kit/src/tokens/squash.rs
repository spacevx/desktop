use std::time::Duration;

use gpui_kit::{Pixels, Rgba, px};

use super::opaque;

pub const COMMIT_MESSAGE_AVATAR_SIZE: u16 = 50;
pub const COMMIT_MESSAGE_DIALOG_WIDTH: Pixels = px(400.0);

pub const PROGRESS_DIALOG_WIDTH: Pixels = px(400.0);
pub const PROGRESS_BAR_HEIGHT: Pixels = px(12.0);
pub const PROGRESS_GREEN_CIRCLE_SIZE: Pixels = px(22.0);
pub const PROGRESS_CHECK_ICON_HEIGHT: u16 = 16;
pub const PROGRESS_ANIMATION: Duration = Duration::from_secs(1);

pub const WARN_FORCE_PUSH_DIALOG_WIDTH: Pixels = px(450.0);

pub const DRAG_ELEMENT_HEIGHT: Pixels = px(50.0);
pub const DRAG_ELEMENT_MINIMUM_WIDTH: Pixels = px(300.0);
pub const DRAG_ELEMENT_COMMIT_MAXIMUM_WIDTH: Pixels = px(300.0);
pub const DRAG_ELEMENT_MOUSE_OFFSET: Pixels = px(15.0);
pub const DRAG_ELEMENT_SHADOW_OFFSET_X: Pixels = px(2.0);
pub const DRAG_ELEMENT_SHADOW_OFFSET_Y: Pixels = px(1.0);
pub const DRAG_ELEMENT_SHADOW_BLUR: Pixels = px(1.0);
pub const STACKED_CARD_OFFSET_X: Pixels = px(7.0);
pub const STACKED_CARD_OFFSET_Y: Pixels = px(5.0);
pub const STACKED_CARD_SHADOW: Pixels = px(1.0);

pub const COUNT_BADGE_SIZE: Pixels = px(18.0);
pub const COUNT_BADGE_TOP: Pixels = px(-22.0);
pub const COUNT_BADGE_LEFT: Pixels = px(20.0);
pub const COUNT_BADGE_FONT_SIZE: Pixels = px(11.0);
pub const COUNT_BADGE_FONT_WEIGHT: f32 = 500.0;
pub const COUNT_BADGE_TOP_COLOR: Rgba = opaque(0xd7, 0x3a, 0x49);
pub const COUNT_BADGE_BOTTOM_COLOR: Rgba = opaque(0xce, 0x2a, 0x39);
pub const COUNT_BADGE_TEXT_COLOR: Rgba = opaque(0xff, 0xff, 0xff);

pub const DRAG_TOOLTIP_BOTTOM: Pixels = px(-35.0);
pub const DRAG_TOOLTIP_DELAY: Duration = Duration::from_millis(1500);
pub const DRAG_TOOLTIP_ICON_HEIGHT: u16 = 16;

pub const INSERTION_ZONE_HEIGHT: Pixels = px(15.0);
pub const AUTO_SCROLL_EDGE: Pixels = px(30.0);
pub const AUTO_SCROLL_STEP: f32 = 5.0;
pub const AUTO_SCROLL_INTERVAL: Duration = Duration::from_millis(30);

pub const KEYBOARD_ELEMENT_LEFT_OFFSET: Pixels = px(20.0);
pub const KEYBOARD_HINT_SCREEN_PADDING: Pixels = px(10.0);
