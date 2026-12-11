mod frame;
mod layers;
mod single;
mod slider;
mod two_up;

use std::{cell::Cell, rc::Rc, sync::Arc};

use desktop_kit::{
    TabBar, TabBarKind, Theme,
    tokens::{Tokens, image_diff as metrics},
};
use desktop_models::ImageDiffType;
use desktop_state::{
    DiffImage, ImageDiffLayout, ImageDiffSettings, ImageSize, difference_image, image_diff_type_at,
    image_diff_type_index, max_fit_size,
};
use gpui_kit::{
    AnyElement, App, AppContext, Bounds, Context, Div, Entity, FocusHandle, IntoElement,
    ParentElement, Pixels, Render, RenderImage, Size, Styled, Subscription, Task, Window,
    base::slider::SliderState, div,
};

use self::{
    frame::{Side, image_size},
    slider::slider_state,
};

const MODE_LABELS: [&str; 4] = ["2-up", "Swipe", "Onion Skin", "Difference"];

enum DifferenceImage {
    Idle,
    Computing { _task: Task<()> },
    Ready(Option<Arc<RenderImage>>),
}

pub(crate) struct ImageDiffView {
    layout: Arc<ImageDiffLayout>,
    settings: Entity<ImageDiffSettings>,
    swipe: Entity<SliderState>,
    onion_skin: Entity<SliderState>,
    swipe_focus: FocusHandle,
    onion_skin_focus: FocusHandle,
    container: Rc<Cell<Size<Pixels>>>,
    difference: DifferenceImage,
    _subscriptions: Vec<Subscription>,
}

struct Pair<'a> {
    previous: &'a DiffImage,
    current: &'a DiffImage,
    container: ImageSize,
}

impl Pair<'_> {
    fn max_size(&self) -> ImageSize {
        if self.previous.pixel_size.is_none() || self.current.pixel_size.is_none() {
            return ImageSize::ZERO;
        }
        max_fit_size(self.previous.size(), self.current.size(), self.container)
    }
}

impl ImageDiffView {
    pub(crate) fn new(layout: Arc<ImageDiffLayout>, cx: &mut Context<'_, Self>) -> Self {
        let settings = ImageDiffSettings::global(cx);
        let swipe = slider_state(metrics::SWIPE_INITIAL_PERCENTAGE, cx);
        let onion_skin = slider_state(metrics::ONION_SKIN_INITIAL_CROSSFADE, cx);
        let subscriptions = vec![
            cx.observe(&settings, |this, _, cx| {
                this.start_difference(cx);
                cx.notify();
            }),
            cx.observe(&swipe, |_, _, cx| cx.notify()),
            cx.observe(&onion_skin, |_, _, cx| cx.notify()),
            cx.on_release(Self::release_difference),
        ];
        let mut this = Self {
            layout,
            settings,
            swipe,
            onion_skin,
            swipe_focus: cx.focus_handle().tab_stop(true),
            onion_skin_focus: cx.focus_handle().tab_stop(true),
            container: Rc::new(Cell::new(Size::default())),
            difference: DifferenceImage::Idle,
            _subscriptions: subscriptions,
        };
        this.start_difference(cx);
        this
    }

    fn kind(&self, cx: &App) -> ImageDiffType {
        self.settings.read(cx).kind()
    }

    fn start_difference(&mut self, cx: &mut Context<'_, Self>) {
        if self.kind(cx) != ImageDiffType::Difference
            || !matches!(self.difference, DifferenceImage::Idle)
        {
            return;
        }
        let ImageDiffLayout::Modified { previous, current } = self.layout.as_ref() else {
            return;
        };
        let (Some(previous), Some(current)) = (previous.source.clone(), current.source.clone())
        else {
            self.difference = DifferenceImage::Ready(None);
            return;
        };
        let work = cx.background_spawn(async move { difference_image(&previous, &current) });
        let task = cx.spawn(async move |this, cx| {
            let image = work.await;
            this.update(cx, |this, cx| {
                this.difference = DifferenceImage::Ready(image);
                cx.notify();
            })
            .ok();
        });
        self.difference = DifferenceImage::Computing { _task: task };
    }

    fn release_difference(&mut self, cx: &mut App) {
        if let DifferenceImage::Ready(Some(image)) =
            std::mem::replace(&mut self.difference, DifferenceImage::Idle)
        {
            cx.drop_image(image, None);
        }
    }

    fn container_tracker(
        &self,
        cx: &Context<'_, Self>,
    ) -> impl FnOnce(Bounds<Pixels>, &mut Window, &mut App) + 'static {
        let recorded = Rc::clone(&self.container);
        let entity = cx.entity_id();
        move |bounds, window, _cx| {
            if recorded.replace(bounds.size) != bounds.size {
                window.on_next_frame(move |_window, cx| cx.notify(entity));
            }
        }
    }

    fn mode_tabs(&self, kind: ImageDiffType, tokens: &Tokens) -> Div {
        let settings = self.settings.clone();
        let bar = MODE_LABELS
            .iter()
            .fold(TabBar::new("image-diff-modes"), |bar, label| {
                bar.tab(*label)
            })
            .kind(TabBarKind::Switch)
            .selected_index(image_diff_type_index(kind))
            .on_tab_clicked(move |index, _window, cx| {
                if let Some(kind) = image_diff_type_at(index) {
                    settings.update(cx, |settings, cx| settings.set_kind(kind, cx));
                }
            });
        div()
            .flex_none()
            .w(metrics::TAB_BAR_WIDTH)
            .max_w_full()
            .mt(tokens.spacing)
            .mx_auto()
            .child(bar)
    }

    fn modified(&self, pair: &Pair<'_>, cx: &mut Context<'_, Self>) -> AnyElement {
        let tokens = Theme::tokens(cx);
        let kind = self.kind(cx);
        let tracker = self.container_tracker(cx);
        let content = match kind {
            ImageDiffType::TwoUp => two_up::render(pair, tracker, tokens),
            ImageDiffType::Swipe => layers::swipe(
                pair,
                &layers::SliderModel {
                    state: &self.swipe,
                    focus: &self.swipe_focus,
                },
                tracker,
                cx,
            ),
            ImageDiffType::OnionSkin => layers::onion_skin(
                pair,
                &layers::SliderModel {
                    state: &self.onion_skin,
                    focus: &self.onion_skin_focus,
                },
                tracker,
                cx,
            ),
            ImageDiffType::Difference => {
                let blended = match &self.difference {
                    DifferenceImage::Ready(image) => image.as_ref(),
                    DifferenceImage::Idle | DifferenceImage::Computing { .. } => None,
                };
                layers::difference(pair, blended, tracker)
            }
        };
        panel(tokens)
            .child(self.mode_tabs(kind, tokens))
            .child(content)
            .into_any_element()
    }
}

fn panel(tokens: &Tokens) -> Div {
    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .p(tokens.spacing)
}

impl Render for ImageDiffView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let container = image_size(self.container.get());
        let layout = Arc::clone(&self.layout);
        match layout.as_ref() {
            ImageDiffLayout::Modified { previous, current } => {
                let pair = Pair {
                    previous,
                    current,
                    container,
                };
                self.modified(&pair, cx)
            }
            ImageDiffLayout::Added(image) => {
                let tracker = self.container_tracker(cx);
                single::render(Side::Current, image, container, tracker, Theme::tokens(cx))
            }
            ImageDiffLayout::Deleted(image) => {
                let tracker = self.container_tracker(cx);
                single::render(Side::Previous, image, container, tracker, Theme::tokens(cx))
            }
            ImageDiffLayout::Nothing => div().into_any_element(),
        }
    }
}

pub(super) fn view_of(layout: &Arc<ImageDiffLayout>, cx: &mut App) -> Entity<ImageDiffView> {
    let layout = Arc::clone(layout);
    cx.new(|cx| ImageDiffView::new(layout, cx))
}
