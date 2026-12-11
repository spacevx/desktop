pub mod accounts;
pub mod app_menu;
pub mod branches;
pub mod changes;
pub mod changes_filter;
pub mod cherry_pick;
pub mod coauthors;
pub mod commits;
pub mod compare;
pub mod credentials;
pub mod dialogs;
pub mod diff;
pub mod form;
mod generated;
pub mod history;
pub mod hooks;
pub mod image_diff;
pub mod integrations;
pub mod layout;
pub mod merge;
pub mod motion;
pub mod preferences;
pub mod rebase;
pub mod recent;
pub mod release;
pub mod repository;
pub mod squash;
pub mod stash;
pub mod toolbar;
pub mod typography;
pub mod window;
pub mod worktrees;

use gpui_kit::{BoxShadow, Pixels, Rgba, point};

pub use generated::Tokens;
pub(crate) use generated::{DARK, LIGHT};

const CHANNEL_MAXIMUM: f32 = 255.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CubicBezier {
    pub first_x: f32,
    pub first_y: f32,
    pub second_x: f32,
    pub second_y: f32,
}

impl CubicBezier {
    pub(crate) const fn new(first_x: f32, first_y: f32, second_x: f32, second_y: f32) -> Self {
        Self {
            first_x,
            first_y,
            second_x,
            second_y,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Border {
    pub width: Pixels,
    pub color: Rgba,
}

impl Border {
    pub(crate) const fn new(width: Pixels, color: Rgba) -> Self {
        Self { width, color }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shadow {
    pub offset: [Pixels; 2],
    pub blur: Pixels,
    pub spread: Pixels,
    pub color: Rgba,
}

impl Shadow {
    pub(crate) const fn new(
        offset: [Pixels; 2],
        blur: Pixels,
        spread: Pixels,
        color: Rgba,
    ) -> Self {
        Self {
            offset,
            blur,
            spread,
            color,
        }
    }

    pub fn to_box_shadow(self) -> BoxShadow {
        let [offset_x, offset_y] = self.offset;
        BoxShadow {
            color: self.color.into(),
            offset: point(offset_x, offset_y),
            blur_radius: self.blur,
            spread_radius: self.spread,
            inset: false,
        }
    }
}

pub(crate) const fn opaque(red: u8, green: u8, blue: u8) -> Rgba {
    translucent(red, green, blue, 1.0)
}

pub(crate) const fn translucent(red: u8, green: u8, blue: u8, alpha: f32) -> Rgba {
    Rgba {
        r: channel(red),
        g: channel(green),
        b: channel(blue),
        a: alpha,
    }
}

#[expect(
    clippy::as_conversions,
    reason = "From<u8> for f32 cannot be called from a const function"
)]
const fn channel(value: u8) -> f32 {
    value as f32 / CHANNEL_MAXIMUM
}
