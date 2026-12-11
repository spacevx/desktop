use desktop_kit::{
    icons::{IconSymbol, icon, octicons},
    tokens::{Tokens, toolbar as metrics},
};
use gpui_kit::{
    Animation, AnimationExt, AnyElement, DefiniteLength, Div, InteractiveElement, IntoElement,
    Pixels, Rgba, SharedString, Styled, Svg, Transformation, div, percentage, relative,
};

use super::{Disclosure, IconMotion};

pub(super) struct Palette {
    pub(super) text: Rgba,
    pub(super) background: Rgba,
    pub(super) border: Rgba,
    pub(super) description: Rgba,
    pub(super) progress: Rgba,
}

impl Palette {
    pub(super) const fn of(disclosure: Disclosure, tokens: &Tokens) -> Self {
        match disclosure {
            Disclosure::Open => Self {
                text: tokens.toolbar_button_active_color,
                background: tokens.toolbar_button_active_background_color,
                border: tokens.toolbar_button_active_border_color,
                description: tokens.text_secondary_color,
                progress: tokens.toolbar_dropdown_open_progress_color,
            },
            Disclosure::Hidden | Disclosure::Closed => Self {
                text: tokens.toolbar_button_color,
                background: tokens.toolbar_button_background_color,
                border: tokens.toolbar_button_border_color,
                description: tokens.toolbar_button_secondary_color,
                progress: tokens.toolbar_button_progress_color,
            },
        }
    }
}

pub(super) struct Tint {
    pub(super) group: SharedString,
    pub(super) rest: Rgba,
    pub(super) hover: Option<Rgba>,
}

impl Tint {
    pub(super) fn apply(&self, glyph: Svg) -> Svg {
        let glyph = glyph.text_color(self.rest);
        match self.hover {
            Some(hover) => {
                glyph.group_hover(self.group.clone(), move |style| style.text_color(hover))
            }
            None => glyph,
        }
    }
}

fn fraction(value: f64) -> DefiniteLength {
    relative(f32::from(Pixels::from(value.clamp(0.0, 1.0))))
}

pub(super) fn leading_icon(
    symbol: IconSymbol,
    motion: IconMotion,
    tint: &Tint,
    tokens: &Tokens,
) -> AnyElement {
    let glyph = tint.apply(icon(symbol, metrics::ICON_HEIGHT).mr(tokens.spacing));
    match motion {
        IconMotion::Still => glyph.into_any_element(),
        IconMotion::Spinning => glyph
            .with_animation(
                "toolbar-button-spin",
                Animation::new(metrics::SPIN_DURATION).repeat(),
                |glyph, delta| glyph.with_transformation(Transformation::rotate(percentage(delta))),
            )
            .into_any_element(),
    }
}

pub(super) fn progress_bar(
    value: f64,
    group: SharedString,
    palette: &Palette,
    tokens: &Tokens,
) -> Div {
    let hover_color = tokens.toolbar_button_hover_progress_color;
    div()
        .absolute()
        .top_0()
        .left_0()
        .h_full()
        .w(fraction(value))
        .bg(palette.progress)
        .group_hover(group, move |style| style.bg(hover_color))
}

pub(super) fn disclosure_arrow(disclosure: Disclosure, tint: &Tint) -> Option<Svg> {
    let symbol = match disclosure {
        Disclosure::Hidden => return None,
        Disclosure::Closed => octicons::TRIANGLE_DOWN,
        Disclosure::Open => octicons::TRIANGLE_UP,
    };
    Some(tint.apply(icon(symbol, metrics::ICON_HEIGHT)))
}
