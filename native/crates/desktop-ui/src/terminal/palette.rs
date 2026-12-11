use desktop_kit::tokens::hooks::{
    TERMINAL_BACKGROUND, TERMINAL_DIM_OPACITY, TERMINAL_FOREGROUND, TERMINAL_UNDERLINE_THICKNESS,
    terminal_bright_index, terminal_indexed_color, terminal_rgb_color,
};
use desktop_state::{TerminalAttribute, TerminalColor, TerminalStyle};
use gpui_kit::{FontStyle, FontWeight, HighlightStyle, Hsla, Rgba, UnderlineStyle};

#[derive(Clone, Copy)]
enum Brightness {
    Normal,
    Bright,
}

fn resolve(color: TerminalColor, brightness: Brightness) -> Option<Rgba> {
    match color {
        TerminalColor::Default => None,
        TerminalColor::Indexed(index) => Some(terminal_indexed_color(match brightness {
            Brightness::Normal => index,
            Brightness::Bright => terminal_bright_index(index),
        })),
        TerminalColor::Rgb(red, green, blue) => Some(terminal_rgb_color(red, green, blue)),
    }
}

pub(super) fn colors(style: &TerminalStyle) -> (Rgba, Option<Rgba>) {
    let brightness = if style.has(TerminalAttribute::Bold) {
        Brightness::Bright
    } else {
        Brightness::Normal
    };
    let foreground = resolve(style.foreground, brightness);
    let background = resolve(style.background, Brightness::Normal);
    if style.has(TerminalAttribute::Inverse) {
        (
            background.unwrap_or(TERMINAL_BACKGROUND),
            Some(foreground.unwrap_or(TERMINAL_FOREGROUND)),
        )
    } else {
        (foreground.unwrap_or(TERMINAL_FOREGROUND), background)
    }
}

pub(super) fn highlight(style: &TerminalStyle) -> HighlightStyle {
    let (foreground, background) = colors(style);
    HighlightStyle {
        color: Some(Hsla::from(foreground)),
        background_color: background.map(Hsla::from),
        font_weight: style
            .has(TerminalAttribute::Bold)
            .then_some(FontWeight::BOLD),
        font_style: style
            .has(TerminalAttribute::Italic)
            .then_some(FontStyle::Italic),
        underline: style
            .has(TerminalAttribute::Underline)
            .then_some(UnderlineStyle {
                thickness: TERMINAL_UNDERLINE_THICKNESS,
                color: None,
                wavy: false,
            }),
        strikethrough: None,
        fade_out: style
            .has(TerminalAttribute::Dim)
            .then_some(1.0 - TERMINAL_DIM_OPACITY),
    }
}

#[cfg(test)]
mod tests {
    use desktop_kit::tokens::hooks::{
        TERMINAL_ANSI_COLORS, TERMINAL_BACKGROUND, TERMINAL_FOREGROUND,
    };
    use desktop_state::{TerminalAttribute, TerminalAttributes, TerminalColor, TerminalStyle};

    use super::colors;

    #[test]
    fn uses_the_default_colours() {
        assert_eq!(
            colors(&TerminalStyle::default()),
            (TERMINAL_FOREGROUND, None)
        );
    }

    #[test]
    fn draws_bold_text_in_bright_colours() {
        let style = TerminalStyle {
            foreground: TerminalColor::Indexed(1),
            attributes: TerminalAttributes::default().with(TerminalAttribute::Bold),
            ..TerminalStyle::default()
        };
        assert_eq!(colors(&style).0, TERMINAL_ANSI_COLORS[9]);
    }

    #[test]
    fn inverse_swaps_the_colours() {
        let style = TerminalStyle {
            background: TerminalColor::Indexed(2),
            attributes: TerminalAttributes::default().with(TerminalAttribute::Inverse),
            ..TerminalStyle::default()
        };
        assert_eq!(
            colors(&style),
            (TERMINAL_ANSI_COLORS[2], Some(TERMINAL_FOREGROUND))
        );
        let plain_inverse = TerminalStyle {
            attributes: TerminalAttributes::default().with(TerminalAttribute::Inverse),
            ..TerminalStyle::default()
        };
        assert_eq!(
            colors(&plain_inverse),
            (TERMINAL_BACKGROUND, Some(TERMINAL_FOREGROUND))
        );
    }
}
