use gpui_kit::{
    AnyElement, App, Axis, Div, ElementId, InteractiveElement, IntoElement, ParentElement,
    RenderOnce, SharedString, Styled, Window, base, div, prelude::FluentBuilder, px,
};

use crate::{
    Availability, Theme,
    style::{KitStyled, RingOffset},
    tokens::{
        Tokens,
        form::{self, ControlPalette},
    },
};

type SelectHandler = Box<dyn Fn(&mut Window, &mut App)>;

const HOVER_GROUP: &str = "radio-button";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RadioSelection {
    #[default]
    Unselected,
    Selected,
}

#[derive(IntoElement)]
pub struct RadioButton {
    id: ElementId,
    label: SharedString,
    description: Option<SharedString>,
    selection: RadioSelection,
    availability: Availability,
    position: Option<(usize, usize)>,
    on_select: Option<SelectHandler>,
    preview: Option<AnyElement>,
}

impl RadioButton {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            description: None,
            selection: RadioSelection::default(),
            availability: Availability::default(),
            position: None,
            on_select: None,
            preview: None,
        }
    }

    #[must_use]
    pub fn preview(mut self, preview: impl IntoElement) -> Self {
        self.preview = Some(preview.into_any_element());
        self
    }

    #[must_use]
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    #[must_use]
    pub const fn selection(mut self, selection: RadioSelection) -> Self {
        self.selection = selection;
        self
    }

    #[must_use]
    pub const fn availability(mut self, availability: Availability) -> Self {
        self.availability = availability;
        self
    }

    #[must_use]
    pub fn on_select(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Box::new(handler));
        self
    }

    const fn positioned(mut self, position: usize, size: usize) -> Self {
        self.position = Some((position, size));
        self
    }
}

pub(crate) fn indicator(
    selection: RadioSelection,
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
        .rounded_full()
        .border_1()
        .bg(controls.background);
    match selection {
        RadioSelection::Unselected => {
            frame
                .border_color(controls.border)
                .when(is_enabled, |frame| {
                    frame.group_hover(HOVER_GROUP, |style| {
                        style.border_color(controls.hover_border)
                    })
                })
        }
        RadioSelection::Selected => frame.border_color(tokens.accent_color).child(
            div()
                .size(form::RADIO_DOT_SIZE)
                .rounded_full()
                .bg(tokens.accent_color),
        ),
    }
}

fn description_line(description: SharedString, tokens: &Tokens) -> Div {
    div()
        .mt(tokens.spacing_half)
        .ml(tokens.spacing_half + form::CONTROL_SIZE)
        .text_color(tokens.text_secondary_color)
        .text_size(tokens.font_size_sm)
        .child(description)
}

struct CardParts {
    preview: AnyElement,
    mark: Div,
    label: SharedString,
    is_selected: bool,
}

fn preview_card(radio: base::Radio, parts: CardParts, tokens: &Tokens) -> base::Radio {
    let CardParts {
        preview,
        mark,
        label,
        is_selected,
    } = parts;
    radio
        .flex_col()
        .w_full()
        .overflow_hidden()
        .pb(tokens.spacing_half)
        .rounded(tokens.border_radius)
        .bordered(tokens.base_border)
        .when(is_selected, |radio| {
            radio.border_color(tokens.box_selected_active_background_color)
        })
        .child(
            div()
                .w_full()
                .mb(tokens.spacing_half)
                .border_b(tokens.base_border.width)
                .border_color(tokens.base_border.color)
                .child(preview),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(tokens.spacing_half)
                .px(tokens.spacing)
                .child(mark)
                .child(label),
        )
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Layout {
    Inline,
    Card,
}

fn wrapper(radio: base::Radio, description: Option<Div>, layout: Layout, tokens: &Tokens) -> Div {
    let wrapper = div().flex().flex_col().items_start();
    let wrapper = match layout {
        Layout::Inline => wrapper,
        Layout::Card => wrapper.flex_1().min_w_0().p(tokens.spacing_half),
    };
    wrapper.child(radio).children(description)
}

fn plain_row(radio: base::Radio, mark: Div, label: SharedString, tokens: &Tokens) -> base::Radio {
    radio
        .flex_row()
        .items_center()
        .gap(tokens.spacing_half)
        .rounded(form::CHECKBOX_RADIUS)
        .child(mark)
        .child(label)
}

impl RenderOnce for RadioButton {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = Theme::tokens(cx);
        let is_enabled = self.availability.is_enabled();
        let is_selected = self.selection == RadioSelection::Selected;
        let description = self
            .description
            .map(|description| description_line(description, tokens));
        let mark = indicator(self.selection, is_enabled, tokens, Theme::controls(cx));
        let layout = if self.preview.is_some() {
            Layout::Card
        } else {
            Layout::Inline
        };
        let radio = base::Radio::new(self.id)
            .checked(is_selected)
            .disabled(!is_enabled)
            .accessibility_label(self.label.clone())
            .group(HOVER_GROUP)
            .flex()
            .focus_visible(|style| {
                style.focus_ring(
                    tokens,
                    RingOffset::Outside(form::CONTROL_FOCUS_RING_OFFSET),
                    tokens.background_color,
                )
            })
            .styles(|styles| styles.disabled(|style| style.opacity(form::DISABLED_OPACITY)))
            .when_some(self.position, |radio, (position, size)| {
                radio.set_position(position, size)
            })
            .when_some(self.on_select, |radio, handler| {
                radio.on_change(move |is_checked, _event, window, cx| {
                    if is_checked {
                        handler(window, cx);
                    }
                })
            });
        let radio = match self.preview {
            Some(preview) => {
                let parts = CardParts {
                    preview,
                    mark,
                    label: self.label,
                    is_selected,
                };
                preview_card(radio, parts, tokens)
            }
            None => plain_row(radio, mark, self.label, tokens),
        };

        wrapper(radio, description, layout, tokens)
    }
}

#[derive(IntoElement)]
pub struct RadioGroup {
    id: ElementId,
    axis: Axis,
    buttons: Vec<RadioButton>,
}

impl RadioGroup {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            axis: Axis::Vertical,
            buttons: Vec::new(),
        }
    }

    #[must_use]
    pub const fn horizontal(mut self) -> Self {
        self.axis = Axis::Horizontal;
        self
    }

    #[must_use]
    pub fn button(mut self, button: RadioButton) -> Self {
        self.buttons.push(button);
        self
    }
}

impl RenderOnce for RadioGroup {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = Theme::tokens(cx);
        let size = self.buttons.len();
        let has_descriptions = self
            .buttons
            .iter()
            .any(|button| button.description.is_some());
        let gap = if has_descriptions {
            tokens.spacing
        } else {
            tokens.spacing_half
        };
        let buttons = self
            .buttons
            .into_iter()
            .enumerate()
            .map(|(index, button)| button.positioned(index + 1, size));

        let group = base::RadioGroup::new(self.id)
            .axis(self.axis)
            .flex()
            .p(px(0.0))
            .children(buttons);
        match self.axis {
            Axis::Vertical => group.flex_col().gap(gap),
            Axis::Horizontal => group.flex_row(),
        }
    }
}
