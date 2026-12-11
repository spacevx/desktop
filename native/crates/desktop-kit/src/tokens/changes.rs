use std::time::Duration;

use gpui_kit::{Pixels, px};

pub const ROW_HEIGHT: Pixels = px(29.0);
pub const LIST_CONTAINER_MINIMUM_HEIGHT: Pixels = px(100.0);
pub const HEADER_CHECKBOX_LABEL_GAP: Pixels = px(7.0);
pub const CHECKBOX_COLUMN_WIDTH: Pixels = px(20.0);
pub const STATUS_ICON_HEIGHT: u16 = 16;
pub const STATUS_ICON_WIDTH: Pixels = px(16.0);
pub const RENAME_ARROW_HEIGHT: u16 = 16;
pub const RENAME_ARROW_PADDING: Pixels = px(10.0);
pub const COMMIT_AVATAR_SIZE: u16 = 25;
pub const SUMMARY_TRAILING_INSET: Pixels = px(20.0);
pub const LENGTH_HINT_EDGE_DISTANCE: Pixels = px(2.0);
pub const LENGTH_HINT_WIDTH: Pixels = px(16.0);
pub const LENGTH_HINT_ICON_HEIGHT: u16 = 12;
pub const DESCRIPTION_HEIGHT: Pixels = px(80.0);
pub const ACTION_BUTTON_WIDTH: Pixels = px(18.0);
pub const ACTION_BUTTON_HEIGHT: Pixels = px(17.0);
pub const ACTION_ICON_HEIGHT: u16 = 13;
pub const COMMIT_SPINNER_HEIGHT: u16 = 12;
pub const COMMIT_SPINNER_PERIOD: Duration = Duration::from_secs(1);
