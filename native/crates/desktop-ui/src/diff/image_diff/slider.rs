use desktop_kit::{Theme, tokens::image_diff as metrics};
use gpui_kit::{
    App, AppContext, Div, Entity, FocusHandle, Hsla, InteractiveElement, IntoElement,
    ParentElement, Pixels, RenderOnce, Styled, Window,
    base::{Slider, SliderIndicator, SliderThumb, SliderTrack, slider::SliderState},
    div, relative,
};

const HOVER_GROUP: &str = "image-diff-slider";

pub(super) fn slider_state(initial: f32, cx: &mut App) -> Entity<SliderState> {
    cx.new(|_| {
        SliderState::new()
            .min(metrics::SLIDER_MINIMUM)
            .max(metrics::SLIDER_MAXIMUM)
            .step(metrics::SLIDER_STEP)
            .default_value(initial)
    })
}

pub(super) fn slider_value(state: &Entity<SliderState>, cx: &App) -> f32 {
    state.read(cx).value().end()
}

fn hovered(color: Hsla) -> Hsla {
    Hsla {
        l: (color.l - metrics::SLIDER_HOVER_LIGHTNESS_ADJUSTMENT).max(0.0),
        ..color
    }
}

#[derive(IntoElement)]
pub(super) struct RangeSlider {
    state: Entity<SliderState>,
    focus: FocusHandle,
    label: &'static str,
    width: Pixels,
}

impl RangeSlider {
    pub(super) fn new(
        state: &Entity<SliderState>,
        focus: &FocusHandle,
        label: &'static str,
        width: Pixels,
    ) -> Self {
        Self {
            state: state.clone(),
            focus: focus.clone(),
            label,
            width,
        }
    }
}

fn track_band() -> Div {
    div()
        .absolute()
        .top((metrics::SLIDER_THUMB_SIZE - metrics::SLIDER_TRACK_THICKNESS) / 2.0)
        .h(metrics::SLIDER_TRACK_THICKNESS)
        .rounded_full()
}

struct Geometry {
    fraction: f32,
    track_width: Pixels,
    value_width: Pixels,
}

impl Geometry {
    fn of(width: Pixels, fraction: f32) -> Self {
        let fraction = fraction.clamp(0.0, 1.0);
        let track_width = (width - metrics::SLIDER_TRACK_INSET * 2.0).max(Pixels::ZERO);
        let travel = (width - metrics::SLIDER_THUMB_SIZE).max(Pixels::ZERO);
        let value_end = metrics::SLIDER_THUMB_SIZE / 2.0
            + travel * fraction
            + metrics::SLIDER_TRACK_THICKNESS / 2.0;
        Self {
            fraction,
            track_width,
            value_width: (value_end - metrics::SLIDER_TRACK_INSET).clamp(Pixels::ZERO, track_width),
        }
    }
}

fn track_layers(geometry: &Geometry, accent: Hsla) -> [Div; 3] {
    let hover = hovered(accent);
    let track = track_band()
        .left(metrics::SLIDER_TRACK_INSET)
        .w(geometry.track_width)
        .bg(metrics::SLIDER_TRACK_COLOR);
    let value = div()
        .absolute()
        .left(metrics::SLIDER_TRACK_INSET)
        .top_0()
        .h_full()
        .w(geometry.value_width)
        .overflow_hidden()
        .child(
            track_band()
                .left_0()
                .w(geometry.track_width)
                .bg(accent)
                .group_hover(HOVER_GROUP, move |style| style.bg(hover)),
        );
    let border = track_band()
        .left(metrics::SLIDER_TRACK_INSET)
        .w(geometry.track_width)
        .border(metrics::SLIDER_BORDER_WIDTH)
        .border_color(metrics::SLIDER_BORDER_COLOR)
        .group_hover(HOVER_GROUP, |style| {
            style.border_color(metrics::SLIDER_HOVER_BORDER_COLOR)
        });
    [track, value, border]
}

fn indicator(state: &Entity<SliderState>, fraction: f32, accent: Hsla) -> SliderIndicator {
    let hover = hovered(accent);
    let half_thumb = metrics::SLIDER_THUMB_SIZE / 2.0;
    let thumb = SliderThumb::new(state)
        .absolute()
        .top_0()
        .left(relative(fraction))
        .ml(-half_thumb)
        .size(metrics::SLIDER_THUMB_SIZE)
        .rounded_full()
        .bg(accent)
        .group_hover(HOVER_GROUP, move |style| style.bg(hover));
    SliderIndicator::new(state)
        .absolute()
        .top_0()
        .bottom_0()
        .left(half_thumb)
        .right(half_thumb)
        .child(thumb)
}

impl RenderOnce for RangeSlider {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let accent = Hsla::from(Theme::tokens(cx).accent_color);
        let geometry = Geometry::of(self.width, self.state.read(cx).percentage().end);
        Slider::new(&self.state)
            .track_focus(&self.focus)
            .accessibility_label(self.label)
            .flex_none()
            .self_center()
            .w(self.width)
            .h(metrics::SLIDER_THUMB_SIZE)
            .m(metrics::SLIDER_MARGIN)
            .child(
                SliderTrack::new(&self.state)
                    .group(HOVER_GROUP)
                    .relative()
                    .size_full()
                    .children(track_layers(&geometry, accent))
                    .child(indicator(&self.state, geometry.fraction, accent)),
            )
    }
}
