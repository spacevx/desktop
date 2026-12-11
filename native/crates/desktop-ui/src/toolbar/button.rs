mod visuals;

use desktop_kit::{
    Availability, Theme, TooltipDirection, TooltipExt,
    icons::IconSymbol,
    style::{KitStyled, RingOffset},
    tokens::{Tokens, form, toolbar as metrics},
};
use gpui_kit::{
    AnyElement, App, ClickEvent, Div, FocusHandle, FontWeight, InteractiveElement, IntoElement,
    MouseButton, MouseDownEvent, ParentElement, Pixels, RenderOnce, SharedString,
    StatefulInteractiveElement, Styled, Window, base, div, prelude::FluentBuilder, px, relative,
};

use self::visuals::{Palette, Tint, disclosure_arrow, leading_icon, progress_bar};

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
type MouseDownHandler = Box<dyn Fn(&MouseDownEvent, &mut Window, &mut App)>;

const OPAQUE: f32 = 1.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum TextOrder {
    #[default]
    DescriptionFirst,
    TitleFirst,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Disclosure {
    #[default]
    Hidden,
    Closed,
    Open,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum IconMotion {
    #[default]
    Still,
    Spinning,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) enum TooltipRule {
    #[default]
    Always,
    WhenTitleOverflows {
        button_width: Pixels,
    },
}

#[derive(IntoElement)]
pub(crate) struct ToolbarButton {
    id: SharedString,
    title: SharedString,
    description: Option<SharedString>,
    icon: Option<(IconSymbol, IconMotion)>,
    text_order: TextOrder,
    tooltip: Option<SharedString>,
    tooltip_rule: TooltipRule,
    availability: Availability,
    progress: Option<f64>,
    disclosure: Disclosure,
    focus: Option<FocusHandle>,
    on_click: Option<ClickHandler>,
    on_context_menu: Option<MouseDownHandler>,
    children: Vec<AnyElement>,
}

impl ToolbarButton {
    pub(crate) fn new(id: &'static str, title: impl Into<SharedString>) -> Self {
        Self {
            id: SharedString::new_static(id),
            title: title.into(),
            description: None,
            icon: None,
            text_order: TextOrder::default(),
            tooltip: None,
            tooltip_rule: TooltipRule::default(),
            availability: Availability::default(),
            progress: None,
            disclosure: Disclosure::default(),
            focus: None,
            on_click: None,
            on_context_menu: None,
            children: Vec::new(),
        }
    }

    pub(crate) fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    pub(crate) const fn icon(mut self, symbol: IconSymbol, motion: IconMotion) -> Self {
        self.icon = Some((symbol, motion));
        self
    }

    pub(crate) const fn text_order(mut self, order: TextOrder) -> Self {
        self.text_order = order;
        self
    }

    pub(crate) fn tooltip(mut self, tooltip: Option<SharedString>) -> Self {
        self.tooltip = tooltip;
        self
    }

    pub(crate) const fn tooltip_rule(mut self, rule: TooltipRule) -> Self {
        self.tooltip_rule = rule;
        self
    }

    pub(crate) const fn availability(mut self, availability: Availability) -> Self {
        self.availability = availability;
        self
    }

    pub(crate) const fn progress(mut self, progress: Option<f64>) -> Self {
        self.progress = progress;
        self
    }

    pub(crate) const fn disclosure(mut self, disclosure: Disclosure) -> Self {
        self.disclosure = disclosure;
        self
    }

    pub(crate) fn track_focus(mut self, focus: &FocusHandle) -> Self {
        self.focus = Some(focus.clone());
        self
    }

    pub(crate) fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Box::new(handler));
        self
    }

    pub(crate) fn on_context_menu(
        mut self,
        handler: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_context_menu = Some(Box::new(handler));
        self
    }

    fn accessibility_label(&self) -> SharedString {
        match (&self.description, self.text_order) {
            (Some(description), TextOrder::DescriptionFirst) => {
                format!("{description}, {}", self.title).into()
            }
            (Some(description), TextOrder::TitleFirst) => {
                format!("{}, {description}", self.title).into()
            }
            (None, _) => self.title.clone(),
        }
    }

    fn text(&mut self, palette: &Palette, tokens: &Tokens) -> Div {
        let title = div()
            .font_weight(FontWeight(f32::from(tokens.font_weight_semibold)))
            .truncate()
            .child(self.title.clone());
        let description = self.description.take().map(|description| {
            div()
                .text_size(tokens.font_size_sm)
                .text_color(palette.description)
                .truncate()
                .child(description)
        });
        let text = div()
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .mr(tokens.spacing)
            .line_height(relative(form::LINE_HEIGHT));
        match self.text_order {
            TextOrder::DescriptionFirst => text.children(description).child(title),
            TextOrder::TitleFirst => text.child(title).children(description),
        }
    }
}

impl ToolbarButton {
    fn title_overflows(&self, button_width: Pixels, window: &Window, tokens: &Tokens) -> bool {
        let glyph_width = px(f32::from(metrics::ICON_HEIGHT));
        let paddings = tokens.spacing + tokens.spacing + tokens.spacing;
        let mut available = button_width - metrics::BUTTON_BORDER_WIDTH - paddings;
        if self.icon.is_some() {
            available -= glyph_width + tokens.spacing;
        }
        if self.disclosure != Disclosure::Hidden {
            available -= glyph_width;
        }
        let mut style = window.text_style();
        style.font_weight = FontWeight(f32::from(tokens.font_weight_semibold));
        let font_size = style.font_size.to_pixels(window.rem_size());
        let run = style.to_run(self.title.len());
        let line = window
            .text_system()
            .shape_line(self.title.clone(), font_size, &[run], None);
        line.width > available
    }

    fn shown_tooltip(&mut self, window: &Window, tokens: &Tokens) -> Option<SharedString> {
        let tooltip = self.tooltip.take()?;
        let is_shown = match self.tooltip_rule {
            TooltipRule::Always => true,
            TooltipRule::WhenTitleOverflows { button_width } => {
                self.title_overflows(button_width, window, tokens)
            }
        };
        is_shown.then_some(tooltip)
    }

    fn surface(&self, palette: &Palette, tokens: &'static Tokens) -> base::Button {
        let is_enabled = self.availability.is_enabled();
        let is_open = self.disclosure == Disclosure::Open;
        let disabled_opacity = match self.progress {
            Some(_) => OPAQUE,
            None => form::DISABLED_OPACITY,
        };
        let focus_background = if is_open {
            palette.background
        } else {
            tokens.toolbar_button_focus_background_color
        };
        let ring = RingOffset::Inside(metrics::BUTTON_FOCUS_RING_INSET);
        base::Button::new(self.id.clone())
            .disabled(!is_enabled)
            .group(self.id.clone())
            .relative()
            .flex()
            .flex_row()
            .items_center()
            .justify_start()
            .size_full()
            .p(tokens.spacing)
            .overflow_hidden()
            .bg(palette.background)
            .text_color(palette.text)
            .border_r(metrics::BUTTON_BORDER_WIDTH)
            .border_color(palette.border)
            .when(is_enabled && !is_open, |button| {
                button.hover(|style| {
                    style
                        .bg(tokens.toolbar_button_hover_background_color)
                        .text_color(tokens.toolbar_button_hover_color)
                        .border_color(tokens.toolbar_button_hover_border_color)
                })
            })
            .focus_visible(|style| {
                style
                    .bg(focus_background)
                    .focus_ring(tokens, ring, focus_background)
            })
            .styles(|styles| styles.disabled(|style| style.opacity(disabled_opacity)))
            .accessibility_label(self.accessibility_label())
            .when(self.disclosure != Disclosure::Hidden, |button| {
                button.aria_expanded(is_open)
            })
            .when_some(self.focus.as_ref(), base::Button::track_focus)
    }
}

impl ParentElement for ToolbarButton {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for ToolbarButton {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = Theme::tokens(cx);
        let palette = Palette::of(self.disclosure, tokens);
        let is_idle = self.availability.is_enabled() && self.disclosure != Disclosure::Open;
        let tint = Tint {
            group: self.id.clone(),
            rest: palette.text,
            hover: is_idle.then_some(tokens.toolbar_button_hover_color),
        };
        let tooltip = self.shown_tooltip(window, tokens);
        let glyph = self
            .icon
            .map(|(symbol, motion)| leading_icon(symbol, motion, &tint, tokens));
        let progress = self
            .progress
            .map(|value| progress_bar(value, self.id.clone(), &palette, tokens));
        let button = self
            .surface(&palette, tokens)
            .children(progress)
            .children(glyph)
            .child(self.text(&palette, tokens))
            .children(std::mem::take(&mut self.children))
            .children(disclosure_arrow(self.disclosure, &tint))
            .when_some(self.on_click, base::Button::on_click);

        div()
            .id(SharedString::from(format!("{}-frame", self.id)))
            .relative()
            .flex()
            .flex_row()
            .items_stretch()
            .flex_1()
            .min_w_0()
            .size_full()
            .when_some(tooltip, |frame, tooltip| {
                frame.with_tooltip(tooltip, TooltipDirection::South)
            })
            .when_some(self.on_context_menu, |frame, handler| {
                frame.on_mouse_down(MouseButton::Right, handler)
            })
            .child(button)
    }
}
