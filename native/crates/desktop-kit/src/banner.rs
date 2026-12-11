use std::time::Duration;

use gpui_kit::{
    AnyElement, App, ClickEvent, ElementId, InteractiveElement, IntoElement, ParentElement,
    RenderOnce, Styled, Window,
    base::{Easing, Presence, PresencePhase, Transition},
    div,
    prelude::FluentBuilder,
};

use crate::{
    Theme,
    close_button::close_button,
    tokens::{layout, motion},
};

type DismissHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BannerPresence {
    #[default]
    Shown,
    Dismissed,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct BannerFrame {
    height: f32,
    opacity: f32,
}

fn ratio(part: Duration, whole: Duration) -> f32 {
    if whole.is_zero() {
        return 1.0;
    }
    part.as_secs_f32() / whole.as_secs_f32()
}

fn stage(progress: f32, start: f32, end: f32) -> f32 {
    if end <= start {
        return 1.0;
    }
    ((progress - start) / (end - start)).clamp(0.0, 1.0)
}

fn frame(phase: PresencePhase, presence: f32) -> BannerFrame {
    match phase {
        PresencePhase::Present => BannerFrame {
            height: 1.0,
            opacity: 1.0,
        },
        PresencePhase::Absent => BannerFrame {
            height: 0.0,
            opacity: 0.0,
        },
        PresencePhase::Entering => {
            let split = ratio(motion::BANNER_ENTER_HEIGHT, enter_duration());
            BannerFrame {
                height: Easing::EaseInOut.sample(stage(presence, 0.0, split)),
                opacity: Easing::EaseIn.sample(stage(presence, split, 1.0)),
            }
        }
        PresencePhase::Exiting => {
            let elapsed = 1.0 - presence;
            let split = ratio(motion::BANNER_EXIT_OPACITY, exit_duration());
            BannerFrame {
                height: 1.0 - Easing::EaseInOut.sample(stage(elapsed, split, 1.0)),
                opacity: 1.0 - Easing::EaseIn.sample(stage(elapsed, 0.0, split)),
            }
        }
    }
}

fn enter_duration() -> Duration {
    motion::BANNER_ENTER_HEIGHT + motion::BANNER_ENTER_OPACITY
}

fn exit_duration() -> Duration {
    motion::BANNER_EXIT_OPACITY + motion::BANNER_EXIT_HEIGHT
}

#[derive(IntoElement)]
pub struct Banner {
    id: ElementId,
    presence: BannerPresence,
    on_dismissed: Option<DismissHandler>,
    children: Vec<AnyElement>,
}

impl Banner {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            presence: BannerPresence::default(),
            on_dismissed: None,
            children: Vec::new(),
        }
    }

    #[must_use]
    pub const fn presence(mut self, presence: BannerPresence) -> Self {
        self.presence = presence;
        self
    }

    #[must_use]
    pub fn on_dismissed(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_dismissed = Some(Box::new(handler));
        self
    }
}

impl ParentElement for Banner {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for Banner {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = Theme::tokens(cx);
        let is_shown = self.presence == BannerPresence::Shown;
        let duration = if is_shown {
            enter_duration()
        } else {
            exit_duration()
        };
        let sample = Presence::new(self.id.clone(), is_shown)
            .transition(Transition::new(duration).easing(Easing::Linear))
            .sample(window, cx);
        if !sample.should_render() {
            return div().into_any_element();
        }
        let frame = frame(sample.phase, sample.progress);
        let close = self.on_dismissed.map(|handler| {
            div()
                .flex()
                .flex_none()
                .mx(tokens.spacing)
                .child(close_button(
                    "dismiss",
                    "Dismiss this message",
                    tokens,
                    handler,
                ))
        });

        div()
            .id(self.id)
            .flex()
            .flex_none()
            .items_center()
            .justify_between()
            .overflow_hidden()
            .h(layout::BANNER_HEIGHT * frame.height)
            .opacity(frame.opacity)
            .pl(tokens.spacing)
            .child(div().flex().items_center().children(self.children))
            .when_some(close, ParentElement::child)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::base::PresencePhase;

    use super::{BannerFrame, frame};

    #[test]
    fn grows_before_fading_in() {
        let halfway = frame(PresencePhase::Entering, 0.3);
        assert!(halfway.height > 0.0 && halfway.height < 1.0);
        assert!(halfway.opacity.abs() < f32::EPSILON);
        let grown = frame(PresencePhase::Entering, 0.8);
        assert!((grown.height - 1.0).abs() < f32::EPSILON);
        assert!(grown.opacity > 0.0 && grown.opacity < 1.0);
    }

    #[test]
    fn fades_out_before_collapsing() {
        let fading = frame(PresencePhase::Exiting, 0.8);
        assert!((fading.height - 1.0).abs() < f32::EPSILON);
        assert!(fading.opacity > 0.0 && fading.opacity < 1.0);
        let collapsing = frame(PresencePhase::Exiting, 0.2);
        assert!(collapsing.opacity.abs() < f32::EPSILON);
        assert!(collapsing.height > 0.0 && collapsing.height < 1.0);
    }

    #[test]
    fn settles_at_the_ends() {
        let shown = BannerFrame {
            height: 1.0,
            opacity: 1.0,
        };
        let hidden = BannerFrame {
            height: 0.0,
            opacity: 0.0,
        };
        assert_eq!(frame(PresencePhase::Present, 1.0), shown);
        assert_eq!(frame(PresencePhase::Absent, 0.0), hidden);
    }
}
