use std::time::Duration;

use gpui_kit::{Pixels, Rgba, px};

use super::opaque;

pub const ROW_LINE_HEIGHT: Pixels = px(20.0);
pub const HUNK_HANDLE_WIDTH: Pixels = px(16.0);
pub const HUNK_HANDLE_ICON_COLOR: Rgba = opaque(0xff, 0xff, 0xff);
pub const HUNK_HANDLE_ICON_OFFSET: Pixels = px(2.0);
pub const CHECK_ICON_HEIGHT: u16 = 12;
pub const LINE_NUMBER_DIGIT_WIDTH: Pixels = px(10.0);
pub const LINE_NUMBER_EXTRA_WIDTH: Pixels = px(5.0);
pub const LINE_NUMBER_CHECK_WIDTH: Pixels = px(20.0);
pub const LINE_NUMBER_CHECK_OFFSET: Pixels = px(3.5);
pub const GUTTER_BORDER_WIDTH: Pixels = px(1.0);
pub const NO_NEWLINE_ICON_HEIGHT: u16 = 8;
pub const NO_NEWLINE_MARGIN: Pixels = px(4.0);
pub const SYNTAX_LINK_UNDERLINE_THICKNESS: Pixels = px(1.0);
pub const STATUS_ICON_HEIGHT: u16 = 16;
pub const KEYBOARD_LINE_SCROLL: Pixels = px(40.0);
pub const KEYBOARD_PAGE_FRACTION: f32 = 0.875;
pub const LIST_OVERDRAW: Pixels = px(200.0);

pub const LOADING_SLOW_THRESHOLD: Duration = Duration::from_millis(150);
pub const LOADING_FADED_OPACITY: f32 = 0.2;
pub const LOADING_SPIN_PERIOD: Duration = Duration::from_secs(1);
pub const LOADING_ICON_HEIGHT: u16 = 16;

pub const LARGE_DIFF_IMAGE_MAXIMUM_HEIGHT: Pixels = px(150.0);
pub const BLANKSLATE_IMAGE_WIDTH_FRACTION: f32 = 0.5;
pub const BLANKSLATE_IMAGE_MINIMUM_WIDTH: Pixels = px(400.0);
pub const BLANKSLATE_IMAGE_MAXIMUM_WIDTH: Pixels = px(800.0);
pub const PARAGRAPH_MARGIN_EMS: f32 = 1.0;

pub const INTERSTITIAL_CONTENT_MAXIMUM_WIDTH: Pixels = px(600.0);
pub const KEY_MINIMUM_WIDTH_EMS: f32 = 1.5;
pub const KEY_MINIMUM_HEIGHT: Pixels = px(16.0);
pub const KEY_PADDING_X: Pixels = px(2.0);
pub const KEY_PADDING_Y: Pixels = px(1.0);
pub const KEY_LINE_HEIGHT: f32 = 1.0;

pub const HUNK_EXPANSION_PADDING_TOP: Pixels = px(4.0);
pub const HUNK_EXPANSION_PADDING_BOTTOM: Pixels = px(1.0);
pub const HUNK_EXPANSION_MARGIN: Pixels = px(1.0);
pub const HUNK_EXPANSION_ICON_HEIGHT: u16 = 16;

pub const OPTIONS_POPOVER_WIDTH: Pixels = px(250.0);
pub const OPTIONS_ICON_HEIGHT: u16 = 16;
pub const OPTIONS_SECTION_SPACING: Pixels = px(6.0);
pub const WHITESPACE_HINT_WIDTH: Pixels = px(275.0);
pub const POPOVER_PARAGRAPH_MARGIN: Pixels = px(12.0);
