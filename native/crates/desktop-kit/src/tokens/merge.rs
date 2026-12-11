use gpui_kit::{Pixels, Rgba, px};

use super::opaque;

pub const CHOOSE_BRANCH_DIALOG_WIDTH: Pixels = px(450.0);
pub const BRANCH_LIST_HEIGHT: Pixels = px(300.0);

pub const MERGE_STATUS_ICON_CONTAINER_HEIGHT: Pixels = px(20.0);
pub const MERGE_STATUS_ICON_HEIGHT: u16 = 16;
pub const MERGE_STATUS_LOADING_COLOR: Rgba = opaque(0xdb, 0xab, 0x09);
pub const MERGE_STATUS_INVALID_COLOR: Rgba = opaque(0xd7, 0x3a, 0x49);
pub const MERGE_STATUS_CLEAN_COLOR: Rgba = opaque(0x28, 0xa7, 0x45);

pub const DROPDOWN_BUTTON_HEIGHT: Pixels = px(30.0);
pub const DROPDOWN_ARROW_HEIGHT: u16 = 16;
pub const DROPDOWN_OPTION_CHECK_HEIGHT: u16 = 16;
pub const DROPDOWN_OPTIONS_BORDER_WIDTH: Pixels = px(1.0);

pub const CONFLICTS_DIALOG_WIDTH: Pixels = px(500.0);
pub const CONFLICTS_SUMMARY_MARGIN_BOTTOM: Pixels = px(20.0);
pub const CONFLICTS_LIST_MAXIMUM_HEIGHT: Pixels = px(285.0);
pub const GREEN_CIRCLE_SIZE: Pixels = px(22.0);
pub const GREEN_CIRCLE_ICON_HEIGHT: u16 = 16;
pub const FILE_ICON_HEIGHT: u16 = 16;
pub const ARROW_MENU_ICON_WIDTH: Pixels = px(10.0);
pub const ARROW_MENU_ICON_HEIGHT: u16 = 14;
pub const DIALOG_BANNER_ICON_HEIGHT: u16 = 16;
pub const DIALOG_BANNER_BORDER_WIDTH: Pixels = px(1.0);

pub const ABORT_DIALOG_WIDTH: Pixels = px(450.0);
pub const FILE_LIST_MAXIMUM_HEIGHT: Pixels = px(175.0);

pub const BANNER_ICON_HEIGHT: u16 = 16;
