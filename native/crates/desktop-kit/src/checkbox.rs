use gpui_kit::{
    App, Div, ElementId, InteractiveElement, IntoElement, ParentElement, Pixels, RenderOnce,
    SharedString, Styled, Window,
    base::{self, CheckboxState},
    div,
    prelude::FluentBuilder,
};

use crate::{
    Availability, Theme,
    icons::{icon, octicons},
    style::{KitStyled, RingOffset},
    tokens::{
        Tokens,
        form::{self, ControlPalette},
    },
};

type ChangeHandler = Box<dyn Fn(CheckboxValue, &mut Window, &mut App)>;

const HOVER_GROUP: &str = "checkbox";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CheckboxValue {
    #[default]
    Off,
    On,
    Mixed,
}

impl CheckboxValue {
    const fn state(self) -> CheckboxState {
        match self {
            Self::Off => CheckboxState::Unchecked,
            Self::On => CheckboxState::Checked,
            Self::Mixed => CheckboxState::Indeterminate,
        }
    }

    const fn of(state: CheckboxState) -> Self {
        match state {
            CheckboxState::Unchecked => Self::Off,
            CheckboxState::Checked => Self::On,
            CheckboxState::Indeterminate => Self::Mixed,
        }
    }
}

#[derive(IntoElement)]
pub struct Checkbox {
    id: ElementId,
    label: SharedString,
    is_label_visible: bool,
    label_gap: Option<Pixels>,
    value: CheckboxValue,
    availability: Availability,
    on_change: Option<ChangeHandler>,
}

impl Checkbox {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            is_label_visible: true,
            label_gap: None,
            value: CheckboxValue::default(),
            availability: Availability::default(),
            on_change: None,
        }
    }

    #[must_use]
    pub const fn without_visible_label(mut self) -> Self {
        self.is_label_visible = false;
        self
    }

    #[must_use]
    pub const fn label_gap(mut self, gap: Pixels) -> Self {
        self.label_gap = Some(gap);
        self
    }

    #[must_use]
    pub const fn value(mut self, value: CheckboxValue) -> Self {
        self.value = value;
        self
    }

    #[must_use]
    pub const fn availability(mut self, availability: Availability) -> Self {
        self.availability = availability;
        self
    }

    #[must_use]
    pub fn on_change(
        mut self,
        handler: impl Fn(CheckboxValue, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Box::new(handler));
        self
    }
}

fn indicator(
    value: CheckboxValue,
    is_enabled: bool,
    tokens: &Tokens,
    controls: &'static ControlPalette,
) -> Div {
    let frame = div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(form::CONTROL_SIZE)
        .rounded(form::CHECKBOX_RADIUS)
        .border_1();
    let mark = |symbol| icon(symbol, form::CHECKBOX_MARK_HEIGHT).text_color(controls.mark);
    let filled = |frame: Div, symbol| {
        frame
            .bg(tokens.accent_color)
            .border_color(tokens.accent_color)
            .child(mark(symbol))
    };
    match value {
        CheckboxValue::Off => frame
            .bg(controls.background)
            .border_color(controls.border)
            .when(is_enabled, |frame| {
                frame.group_hover(HOVER_GROUP, |style| {
                    style.border_color(controls.hover_border)
                })
            }),
        CheckboxValue::On => filled(frame, octicons::CHECK),
        CheckboxValue::Mixed => filled(frame, octicons::DASH),
    }
}

impl RenderOnce for Checkbox {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = Theme::tokens(cx);
        let is_enabled = self.availability.is_enabled();

        base::Checkbox::new(self.id)
            .state(self.value.state())
            .disabled(!is_enabled)
            .accessibility_label(self.label.clone())
            .group(HOVER_GROUP)
            .flex()
            .flex_row()
            .items_center()
            .when(self.is_label_visible, |checkbox| {
                checkbox.gap(self.label_gap.unwrap_or(tokens.spacing_half))
            })
            .rounded(form::CHECKBOX_RADIUS)
            .focus_visible(|style| {
                style.focus_ring(
                    tokens,
                    RingOffset::Outside(form::CONTROL_FOCUS_RING_OFFSET),
                    tokens.background_color,
                )
            })
            .styles(|styles| styles.disabled(|style| style.opacity(form::DISABLED_OPACITY)))
            .when_some(self.on_change, |checkbox, handler| {
                checkbox.on_change(move |state, _event, window, cx| {
                    handler(CheckboxValue::of(state), window, cx);
                })
            })
            .child(indicator(
                self.value,
                is_enabled,
                tokens,
                Theme::controls(cx),
            ))
            .when(self.is_label_visible, |checkbox| checkbox.child(self.label))
    }
}
