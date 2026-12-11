use gpui_kit::{Pixels, Rgba, px};

use super::opaque;

pub const WORKTREE_BUTTON_WIDTH: Pixels = px(230.0);
pub const WORKTREE_FOLDOUT_MINIMUM_WIDTH: Pixels = px(365.0);
pub const WORKTREE_ROW_HEIGHT: Pixels = px(30.0);
pub const WORKTREE_ICON_WIDTH: Pixels = px(16.0);
pub const WORKTREE_ICON_HEIGHT: u16 = 16;
pub const WORKTREE_NAME_MAXIMUM_WIDTH: f32 = 0.65;
pub const WORKTREE_NAME_FLEX_GROW: f32 = 2.0;

pub const ADD_WORKTREE_DIALOG_WIDTH: Pixels = px(500.0);
pub const DELETE_WORKTREE_FAILED_MAXIMUM_WIDTH: Pixels = px(750.0);

pub const TERMINAL_FONT_SIZE: Pixels = px(12.0);
pub const TERMINAL_LINE_HEIGHT: Pixels = px(14.0);
pub const TERMINAL_ROWS: f32 = 8.0;
pub const TERMINAL_COLUMN_WIDTH: Pixels = px(6.6);
pub const TERMINAL_COLUMNS: f32 = 80.0;
pub const TERMINAL_BACKGROUND_COLOR: Rgba = opaque(0x00, 0x00, 0x00);
pub const TERMINAL_TEXT_COLOR: Rgba = opaque(0xff, 0xff, 0xff);
