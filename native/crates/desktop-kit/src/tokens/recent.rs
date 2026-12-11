use gpui_kit::{Pixels, Rgba, px};

use super::translucent;

pub const AUTOCOMPLETION_ROW_HEIGHT: Pixels = px(29.0);
pub const AUTOCOMPLETION_POPUP_MAXIMUM_HEIGHT: Pixels = px(100.0);
pub const AUTOCOMPLETION_POPUP_WIDTH: Pixels = px(250.0);
pub const AUTOCOMPLETION_ANCHOR_OFFSET: Pixels = px(4.0);
pub const AUTOCOMPLETION_ICON_HEIGHT: u16 = 16;
pub const AUTOCOMPLETION_SHADOW_BLUR: Pixels = px(8.0);
pub const AUTOCOMPLETION_SHADOW_COLOR: Rgba = translucent(0x00, 0x00, 0x00, 0.3);

pub const ADD_WORKTREE_AUTOCOMPLETION_WIDTH: Pixels = px(350.0);
