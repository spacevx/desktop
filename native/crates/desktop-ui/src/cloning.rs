use std::time::Instant;

use desktop_kit::{
    Theme,
    icons::{icon, octicons},
    tokens::{Tokens, dialogs as metrics},
};
use desktop_state::{AppState, CloningRepository};
use gpui_kit::{
    AnyElement, Bounds, ContentMask, Context, Div, FontWeight, Hsla, IntoElement, ParentElement,
    PathBuilder, Pixels, Render, SharedString, Styled, Subscription, Window, canvas, div, point,
    px, relative,
};

pub(crate) struct CloningRepositoryView {
    started: Instant,
    _subscription: Subscription,
}

impl CloningRepositoryView {
    pub(crate) fn new(_window: &mut Window, cx: &mut Context<'_, Self>) -> Self {
        let app_state = AppState::global(cx);
        Self {
            started: Instant::now(),
            _subscription: cx.observe(&app_state, |_, _, cx| cx.notify()),
        }
    }

    fn stripe_offset(&self) -> Pixels {
        let period = metrics::PROGRESS_STRIPE_PERIOD.as_secs_f32();
        let phase = (self.started.elapsed().as_secs_f32() % period) / period;
        metrics::PROGRESS_STRIPE_TRAVEL * phase
    }
}

fn paint_stripes(bounds: Bounds<Pixels>, offset: Pixels, color: Hsla, window: &mut Window) {
    let tile = metrics::PROGRESS_STRIPE_TILE_WIDTH;
    let slant = bounds.size.height;
    let span = tile + slant;
    let start = span * metrics::PROGRESS_STRIPE_START;
    let end = span * metrics::PROGRESS_STRIPE_END;
    let shift = px(f32::from(offset) % f32::from(tile));
    window.with_content_mask(Some(ContentMask { bounds }), |window| {
        let mut left = bounds.left() - tile + shift;
        while left < bounds.right() {
            let mut stripe = PathBuilder::fill();
            stripe.move_to(point(left + start, bounds.top()));
            stripe.line_to(point(left + end, bounds.top()));
            stripe.line_to(point(left + end - slant, bounds.bottom()));
            stripe.line_to(point(left + start - slant, bounds.bottom()));
            stripe.close();
            if let Ok(path) = stripe.build() {
                window.paint_path(path, color);
            }
            left += tile;
        }
    });
}

#[expect(
    clippy::as_conversions,
    clippy::cast_possible_truncation,
    reason = "a progress fraction is clamped between zero and one, which an f32 represents"
)]
const fn fraction(value: f64) -> f32 {
    value.clamp(0.0, 1.0) as f32
}

fn progress_track(tokens: &Tokens) -> Div {
    div()
        .w_full()
        .h(metrics::PROGRESS_HEIGHT)
        .mb(tokens.spacing)
        .bg(tokens.box_alt_background_color)
}

fn determinate_progress(value: f32, tokens: &Tokens) -> Div {
    progress_track(tokens).child(div().h_full().w(relative(value)).bg(tokens.text_color))
}

fn indeterminate_progress(offset: Pixels, tokens: &Tokens) -> Div {
    let color = Hsla::from(tokens.text_color);
    progress_track(tokens).child(
        canvas(
            |_bounds, _window, _cx| {},
            move |bounds, (), window, _cx| paint_stripes(bounds, offset, color, window),
        )
        .size_full(),
    )
}

fn title(name: &str, tokens: &Tokens) -> Div {
    div()
        .flex()
        .flex_row()
        .items_center()
        .max_w_full()
        .mb(tokens.spacing)
        .child(
            icon(octicons::DESKTOP_DOWNLOAD, metrics::CLONING_ICON_HEIGHT)
                .mr(tokens.spacing)
                .mt(metrics::CLONING_ICON_TOP_MARGIN)
                .text_color(tokens.text_color),
        )
        .child(
            div()
                .min_w_0()
                .text_size(tokens.font_size_xl)
                .font_weight(FontWeight(f32::from(tokens.font_weight_light)))
                .truncate()
                .child(format!("Cloning {name}")),
        )
}

impl CloningRepositoryView {
    fn progress(&self, cloning: &CloningRepository, tokens: &Tokens, window: &Window) -> Div {
        let value = cloning
            .progress
            .as_ref()
            .map(|progress| progress.value)
            .filter(|value| *value > 0.0);
        if let Some(value) = value {
            return determinate_progress(fraction(value), tokens);
        }
        window.request_animation_frame();
        indeterminate_progress(self.stripe_offset(), tokens)
    }

    fn content(&self, cloning: &CloningRepository, window: &Window, cx: &Context<'_, Self>) -> Div {
        let tokens = Theme::tokens(cx);
        let viewport_height = window.viewport_size().height;
        let description = cloning
            .progress
            .as_ref()
            .and_then(|progress| progress.description.clone())
            .map_or_default(SharedString::from);
        div()
            .flex()
            .flex_col()
            .flex_grow(1.0)
            .justify_center()
            .items_center()
            .self_center()
            .w(metrics::CLONING_VIEW_WIDTH)
            .mt(metrics::CLONING_VIEW_TOP_MARGIN)
            .p(tokens.spacing_double)
            .child(title(cloning.name(), tokens))
            .child(self.progress(cloning, tokens, window))
            .child(
                div()
                    .max_w_full()
                    .h(viewport_height * metrics::CLONING_DETAILS_HEIGHT_FRACTION)
                    .mb(viewport_height * metrics::CLONING_DETAILS_BOTTOM_MARGIN_FRACTION)
                    .overflow_hidden()
                    .child(description),
            )
    }
}

impl Render for CloningRepositoryView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let app_state = AppState::global(cx);
        let element: AnyElement = match app_state.read(cx).cloning() {
            Some(cloning) => self.content(cloning, window, cx).into_any_element(),
            None => div().flex_1().into_any_element(),
        };
        element
    }
}
