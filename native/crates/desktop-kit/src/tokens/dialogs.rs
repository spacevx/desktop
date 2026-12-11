use std::time::Duration;

use gpui_kit::{Pixels, px};

pub const ADD_EXISTING_REPOSITORY_WIDTH: Pixels = px(400.0);
pub const CREATE_REPOSITORY_WIDTH: Pixels = px(400.0);
pub const CLONE_REPOSITORY_WIDTH: Pixels = px(500.0);
pub const CONFIRM_REMOVE_REPOSITORY_WIDTH: Pixels = px(450.0);
pub const APP_ERROR_CONTENT_MAXIMUM_HEIGHT: Pixels = px(400.0);
pub const DESCRIPTION_ICON_HEIGHT: u16 = 16;
pub const BANNER_ICON_HEIGHT: u16 = 16;
pub const BANNER_BORDER_WIDTH: Pixels = px(1.0);

pub const BLANK_SLATE_PADDING_SCALE: f32 = 6.0;
pub const BLANK_SLATE_PANE_FRACTION: f32 = 0.5;
pub const BLANK_SLATE_ACTION_ICON_HEIGHT: u16 = 24;
pub const BLANK_SLATE_TIP_ICON_HEIGHT: u16 = 16;
pub const BLANK_SLATE_TIP_BORDER_WIDTH: Pixels = px(2.0);
pub const BLANK_SLATE_TOP_GRAPHIC_RIGHT: Pixels = px(80.0);
pub const BLANK_SLATE_TOP_GRAPHIC_TOP: Pixels = px(40.0);
pub const BLANK_SLATE_TOP_GRAPHIC_HEIGHT_FRACTION: f32 = 0.2;
pub const BLANK_SLATE_BOTTOM_GRAPHIC_HEIGHT_FRACTION: f32 = 0.4;

pub const CLONING_VIEW_WIDTH: Pixels = px(600.0);
pub const CLONING_VIEW_TOP_MARGIN: Pixels = px(-60.0);
pub const CLONING_ICON_HEIGHT: u16 = 32;
pub const CLONING_ICON_TOP_MARGIN: Pixels = px(4.0);
pub const CLONING_DETAILS_HEIGHT_FRACTION: f32 = 0.3;
pub const CLONING_DETAILS_BOTTOM_MARGIN_FRACTION: f32 = 0.2;
pub const PROGRESS_HEIGHT: Pixels = px(10.0);
pub const PROGRESS_STRIPE_TILE_WIDTH: Pixels = px(25.0);
pub const PROGRESS_STRIPE_START: f32 = 0.33;
pub const PROGRESS_STRIPE_END: f32 = 0.66;
pub const PROGRESS_STRIPE_TRAVEL: Pixels = px(100.0);
pub const PROGRESS_STRIPE_PERIOD: Duration = Duration::from_secs(5);
