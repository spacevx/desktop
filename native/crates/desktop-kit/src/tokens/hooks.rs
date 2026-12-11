use gpui_kit::{Pixels, Rgba, px};

use super::{opaque, translucent};

pub const TERMINAL_COLUMNS: usize = 80;
pub const COMMIT_PROGRESS_TERMINAL_ROWS: usize = 20;
pub const HOOK_FAILED_TERMINAL_ROWS: usize = 15;
pub const TERMINAL_FONT_SIZE: Pixels = px(12.0);
pub const TERMINAL_LINE_HEIGHT: f32 = 1.0;
pub const TERMINAL_FALLBACK_CELL_WIDTH: Pixels = px(6.6);
pub const TERMINAL_FALLBACK_CELL_HEIGHT: Pixels = px(14.0);
pub const TERMINAL_DIM_OPACITY: f32 = 0.5;
pub const TERMINAL_UNDERLINE_THICKNESS: Pixels = px(1.0);

pub const HOOK_DIALOG_MAXIMUM_WIDTH: Pixels = px(800.0);
pub const COMMIT_PROGRESS_BUTTON_WIDTH: Pixels = px(30.0);
pub const COMMIT_PROGRESS_ICON_HEIGHT: u16 = 12;

pub const TERMINAL_BACKGROUND: Rgba = opaque(0x00, 0x00, 0x00);
pub const TERMINAL_FOREGROUND: Rgba = opaque(0xff, 0xff, 0xff);
pub const TERMINAL_SELECTION_BACKGROUND: Rgba = translucent(0xff, 0xff, 0xff, 0.3);

pub const TERMINAL_ANSI_COLORS: [Rgba; 16] = [
    opaque(0x2e, 0x34, 0x36),
    opaque(0xcc, 0x00, 0x00),
    opaque(0x4e, 0x9a, 0x06),
    opaque(0xc4, 0xa0, 0x00),
    opaque(0x34, 0x65, 0xa4),
    opaque(0x75, 0x50, 0x7b),
    opaque(0x06, 0x98, 0x9a),
    opaque(0xd3, 0xd7, 0xcf),
    opaque(0x55, 0x57, 0x53),
    opaque(0xef, 0x29, 0x29),
    opaque(0x8a, 0xe2, 0x34),
    opaque(0xfc, 0xe9, 0x4f),
    opaque(0x72, 0x9f, 0xcf),
    opaque(0xad, 0x7f, 0xa8),
    opaque(0x34, 0xe2, 0xe2),
    opaque(0xee, 0xee, 0xec),
];

const ANSI_COLOR_COUNT: u8 = 16;
const BRIGHT_OFFSET: u8 = 8;
const COLOR_CUBE_LEVELS: [u8; 6] = [0x00, 0x5f, 0x87, 0xaf, 0xd7, 0xff];
const COLOR_CUBE_SIDE: u8 = 6;
const COLOR_CUBE_END: u8 = 232;
const GREY_START: u8 = 8;
const GREY_STEP: u8 = 10;

fn cube_level(index: u8) -> u8 {
    COLOR_CUBE_LEVELS
        .get(usize::from(index))
        .copied()
        .unwrap_or(u8::MAX)
}

pub fn terminal_indexed_color(index: u8) -> Rgba {
    if index < ANSI_COLOR_COUNT {
        return TERMINAL_ANSI_COLORS
            .get(usize::from(index))
            .copied()
            .unwrap_or(TERMINAL_FOREGROUND);
    }
    if index < COLOR_CUBE_END {
        let offset = index - ANSI_COLOR_COUNT;
        let red = offset / (COLOR_CUBE_SIDE * COLOR_CUBE_SIDE);
        let green = offset / COLOR_CUBE_SIDE % COLOR_CUBE_SIDE;
        let blue = offset % COLOR_CUBE_SIDE;
        return opaque(cube_level(red), cube_level(green), cube_level(blue));
    }
    let grey = GREY_START.saturating_add((index - COLOR_CUBE_END).saturating_mul(GREY_STEP));
    opaque(grey, grey, grey)
}

pub const fn terminal_rgb_color(red: u8, green: u8, blue: u8) -> Rgba {
    opaque(red, green, blue)
}

pub const fn terminal_bright_index(index: u8) -> u8 {
    if index < BRIGHT_OFFSET {
        index + BRIGHT_OFFSET
    } else {
        index
    }
}

#[cfg(test)]
mod tests {
    use super::{opaque, terminal_bright_index, terminal_indexed_color};

    #[test]
    fn resolves_the_xterm_palette() {
        assert_eq!(terminal_indexed_color(1), opaque(0xcc, 0x00, 0x00));
        assert_eq!(terminal_indexed_color(15), opaque(0xee, 0xee, 0xec));
        assert_eq!(terminal_indexed_color(16), opaque(0, 0, 0));
        assert_eq!(terminal_indexed_color(208), opaque(0xff, 0x87, 0x00));
        assert_eq!(terminal_indexed_color(231), opaque(0xff, 0xff, 0xff));
        assert_eq!(terminal_indexed_color(232), opaque(8, 8, 8));
        assert_eq!(terminal_indexed_color(255), opaque(238, 238, 238));
    }

    #[test]
    fn brightens_only_the_first_eight_colours() {
        assert_eq!(terminal_bright_index(1), 9);
        assert_eq!(terminal_bright_index(9), 9);
        assert_eq!(terminal_bright_index(200), 200);
    }
}
