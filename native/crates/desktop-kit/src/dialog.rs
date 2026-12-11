mod header;
mod ok_cancel_button_group;

use std::rc::Rc;

use gpui_kit::{
    AnyElement, App, Div, ElementId, FocusHandle, IntoElement, ParentElement, Pixels, RenderOnce,
    Rgba, SharedString, Styled, Window,
    base::{self, DialogBackdrop, DialogPopup, Easing, Presence, Transition},
    div,
    prelude::FluentBuilder,
    px, relative,
};

pub use self::header::HeaderSeparator;
use self::header::{DialogAction, HeaderTitle, header};
pub use self::ok_cancel_button_group::{CancelButton, OkAction, OkCancelButtonGroup};
use crate::{
    Theme,
    icons::{IconSymbol, icon, octicons},
    style::KitStyled,
    tokens::{Tokens, form, layout, motion},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DialogKind {
    #[default]
    Normal,
    Warning,
    Error,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DialogPresence {
    #[default]
    Open,
    Closed,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DialogDismissal {
    #[default]
    Allowed,
    NotFromBackdrop,
    Disabled,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DefaultAction {
    #[default]
    Submit,
    Dismiss,
}

#[derive(Clone)]
pub struct DialogHandle {
    focus: FocusHandle,
}

impl DialogHandle {
    pub fn new(cx: &mut App) -> Self {
        Self {
            focus: cx.focus_handle(),
        }
    }

    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        self.focus.focus(window, cx);
    }
}

#[derive(IntoElement)]
pub struct Dialog {
    id: ElementId,
    handle: DialogHandle,
    title: SharedString,
    title_content: Option<AnyElement>,
    header_separator: HeaderSeparator,
    close_focus: Option<FocusHandle>,
    kind: DialogKind,
    presence: DialogPresence,
    dismissal: DialogDismissal,
    default_action: DefaultAction,
    width: Option<Pixels>,
    maximum_width: Pixels,
    on_submit: Option<DialogAction>,
    on_dismissed: Option<DialogAction>,
    banner: Option<AnyElement>,
    footer: Option<AnyElement>,
    children: Vec<AnyElement>,
}

impl Dialog {
    pub fn new(
        id: impl Into<ElementId>,
        handle: &DialogHandle,
        title: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            handle: handle.clone(),
            title: title.into(),
            title_content: None,
            header_separator: HeaderSeparator::default(),
            close_focus: None,
            kind: DialogKind::default(),
            presence: DialogPresence::default(),
            dismissal: DialogDismissal::default(),
            default_action: DefaultAction::default(),
            width: None,
            maximum_width: layout::DIALOG_MAXIMUM_WIDTH,
            on_submit: None,
            on_dismissed: None,
            banner: None,
            footer: None,
            children: Vec::new(),
        }
    }

    #[must_use]
    pub fn title_content(mut self, content: impl IntoElement) -> Self {
        self.title_content = Some(content.into_any_element());
        self
    }

    #[must_use]
    pub const fn header_separator(mut self, separator: HeaderSeparator) -> Self {
        self.header_separator = separator;
        self
    }

    #[must_use]
    pub fn close_button_focus(mut self, focus: &FocusHandle) -> Self {
        self.close_focus = Some(focus.clone());
        self
    }

    #[must_use]
    pub const fn kind(mut self, kind: DialogKind) -> Self {
        self.kind = kind;
        self
    }

    #[must_use]
    pub const fn presence(mut self, presence: DialogPresence) -> Self {
        self.presence = presence;
        self
    }

    #[must_use]
    pub const fn dismissal(mut self, dismissal: DialogDismissal) -> Self {
        self.dismissal = dismissal;
        self
    }

    #[must_use]
    pub const fn default_action(mut self, action: DefaultAction) -> Self {
        self.default_action = action;
        self
    }

    #[must_use]
    pub const fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    #[must_use]
    pub const fn maximum_width(mut self, width: Pixels) -> Self {
        self.maximum_width = width;
        self
    }

    #[must_use]
    pub fn on_submit(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_submit = Some(Rc::new(handler));
        self
    }

    #[must_use]
    pub fn on_dismissed(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_dismissed = Some(Rc::new(handler));
        self
    }

    #[must_use]
    pub fn banner(mut self, banner: impl IntoElement) -> Self {
        self.banner = Some(banner.into_any_element());
        self
    }

    #[must_use]
    pub fn footer(mut self, footer: impl IntoElement) -> Self {
        self.footer = Some(footer.into_any_element());
        self
    }
}

impl ParentElement for Dialog {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

fn kind_icon(kind: DialogKind, tokens: &Tokens) -> Option<(IconSymbol, Rgba)> {
    match kind {
        DialogKind::Normal => None,
        DialogKind::Warning => Some((octicons::ALERT, tokens.dialog_warning_color)),
        DialogKind::Error => Some((octicons::STOP, tokens.dialog_error_color)),
    }
}

fn content(kind: DialogKind, children: Vec<AnyElement>, tokens: &Tokens) -> Div {
    let body = div()
        .flex()
        .flex_col()
        .gap(tokens.spacing)
        .p(tokens.spacing_double);
    let Some((symbol, color)) = kind_icon(kind, tokens) else {
        return body.children(children);
    };
    let icon_size = px(f32::from(layout::DIALOG_ICON_SIZE));
    body.relative()
        .ml(tokens.spacing_double)
        .pl(tokens.spacing_double + icon_size)
        .min_h(tokens.spacing_double + tokens.spacing_double + tokens.spacing_half + icon_size)
        .child(
            icon(symbol, layout::DIALOG_ICON_SIZE)
                .absolute()
                .left_0()
                .top(tokens.spacing_double)
                .text_color(color),
        )
        .children(children)
}

fn footer(footer: AnyElement, tokens: &Tokens) -> Div {
    div()
        .flex()
        .flex_col()
        .flex_none()
        .p(tokens.spacing_double)
        .border_t(tokens.base_border.width)
        .border_color(tokens.base_border.color)
        .child(footer)
}

struct Surface {
    title: HeaderTitle,
    kind: DialogKind,
    width: Option<Pixels>,
    maximum_width: Pixels,
    banner: Option<AnyElement>,
    footer: Option<AnyElement>,
    children: Vec<AnyElement>,
}

impl Surface {
    fn popup(
        self,
        opacity: f32,
        on_close: Option<DialogAction>,
        tokens: &'static Tokens,
    ) -> DialogPopup {
        DialogPopup::new()
            .flex()
            .flex_col()
            .min_w(layout::DIALOG_MINIMUM_WIDTH)
            .max_w(self.maximum_width)
            .when_some(self.width, Styled::w)
            .bordered(tokens.base_border)
            .rounded(tokens.border_radius)
            .bg(tokens.background_color)
            .text_color(tokens.text_color)
            .text_size(tokens.font_size)
            .line_height(relative(form::LINE_HEIGHT))
            .shadow(vec![tokens.base_box_shadow.to_box_shadow()])
            .opacity(opacity)
            .child(header(self.title, on_close, tokens))
            .children(self.banner)
            .child(content(self.kind, self.children, tokens))
            .when_some(self.footer, |popup, element| {
                popup.child(footer(element, tokens))
            })
    }
}

fn opacity(
    id: ElementId,
    presence: DialogPresence,
    window: &mut Window,
    cx: &mut App,
) -> Option<f32> {
    let (is_open, duration) = match presence {
        DialogPresence::Open => (true, motion::DIALOG_BACKDROP_FADE),
        DialogPresence::Closed => (false, motion::DIALOG_CLOSE),
    };
    let sample = Presence::new(id, is_open)
        .transition(Transition::new(duration).easing(Easing::EaseIn))
        .sample(window, cx);
    sample
        .should_render()
        .then(|| sample.progress.clamp(0.0, 1.0))
}

fn run(action: Option<&DialogAction>, window: &mut Window, cx: &mut App) {
    if let Some(action) = action {
        action(window, cx);
    }
}

impl RenderOnce for Dialog {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = Theme::tokens(cx);
        let Some(opacity) = opacity(self.id, self.presence, window, cx) else {
            return div().into_any_element();
        };
        let is_dismissable = self.dismissal != DialogDismissal::Disabled;
        let is_backdrop_dismissable = self.dismissal == DialogDismissal::Allowed;
        let dismiss = self.on_dismissed.filter(|_| is_dismissable);
        let confirm = match self.default_action {
            DefaultAction::Submit => self.on_submit,
            DefaultAction::Dismiss => dismiss.clone(),
        };
        let cancel = dismiss.clone();

        let surface = Surface {
            title: HeaderTitle {
                text: self.title.clone(),
                content: self.title_content,
                separator: self.header_separator,
                close_focus: self.close_focus,
            },
            kind: self.kind,
            width: self.width,
            maximum_width: self.maximum_width,
            banner: self.banner,
            footer: self.footer,
            children: self.children,
        };
        let popup = surface.popup(opacity, dismiss, tokens);

        base::Dialog::new(cx)
            .open(true)
            .focus_handle(self.handle.focus)
            .accessibility_label(self.title)
            .close_on_escape(true)
            .close_on_backdrop_press(is_backdrop_dismissable)
            .on_cancel(move |_event, window, cx| {
                run(cancel.as_ref(), window, cx);
                false
            })
            .on_ok(move |_event, window, cx| {
                run(confirm.as_ref(), window, cx);
                false
            })
            .backdrop(
                DialogBackdrop::new()
                    .size_full()
                    .bg(tokens.overlay_background_color)
                    .opacity(opacity),
            )
            .popup(popup)
            .into_any_element()
    }
}
