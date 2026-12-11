use std::time::Duration;

pub const BANNER_ENTER_HEIGHT: Duration = Duration::from_millis(300);
pub const BANNER_ENTER_OPACITY: Duration = Duration::from_millis(200);
pub const BANNER_EXIT_OPACITY: Duration = Duration::from_millis(175);
pub const BANNER_EXIT_HEIGHT: Duration = Duration::from_millis(225);
pub const DIALOG_OPEN: Duration = Duration::from_millis(250);
pub const DIALOG_CLOSE: Duration = Duration::from_millis(100);
pub const DIALOG_BACKDROP_FADE: Duration = Duration::from_millis(100);
pub const DIALOG_OPEN_SCALE: f32 = 0.75;
pub const DIALOG_CLOSE_SCALE: f32 = 0.25;
pub const TOOLTIP_SHOW_DELAY: Duration = Duration::from_millis(400);
pub const TOOLTIP_GRACE_PERIOD: Duration = Duration::ZERO;
