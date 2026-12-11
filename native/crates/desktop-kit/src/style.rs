use gpui_kit::{AbsoluteLength, BoxShadow, Pixels, Rgba, Styled, point, px};

use crate::tokens::{Border, Tokens, form};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RingOffset {
    Outside(Pixels),
    Inside(Pixels),
}

pub trait KitStyled: Styled + Sized {
    #[must_use]
    fn bordered(mut self, border: Border) -> Self {
        let width = Some(AbsoluteLength::Pixels(border.width));
        let widths = &mut self.style().border_widths;
        widths.top = width;
        widths.right = width;
        widths.bottom = width;
        widths.left = width;
        self.border_color(border.color)
    }

    #[must_use]
    fn focus_ring(self, tokens: &Tokens, offset: RingOffset, surface: Rgba) -> Self {
        self.shadow(focus_ring(tokens, offset, surface))
    }
}

impl<T: Styled + Sized> KitStyled for T {}

pub fn focus_ring(tokens: &Tokens, offset: RingOffset, surface: Rgba) -> Vec<BoxShadow> {
    let (gap, inset) = match offset {
        RingOffset::Outside(gap) => (gap, false),
        RingOffset::Inside(gap) => (gap, true),
    };
    let band = |spread: Pixels, color: Rgba| BoxShadow {
        color: color.into(),
        offset: point(px(0.0), px(0.0)),
        blur_radius: px(0.0),
        spread_radius: spread,
        inset,
    };
    let ring = band(gap + form::FOCUS_RING_WIDTH, tokens.focus_color);
    if gap > px(0.0) {
        vec![ring, band(gap, surface)]
    } else {
        vec![ring]
    }
}
