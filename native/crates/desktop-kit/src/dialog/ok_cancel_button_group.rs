use gpui_kit::{
    App, ClickEvent, FocusHandle, IntoElement, ParentElement, RenderOnce, SharedString, Styled,
    Window, div, prelude::FluentBuilder,
};

use crate::{Availability, Button, ButtonKind, Theme, tokens::layout};

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

const DEFAULT_OK_TEXT: &str = "Ok";
const DEFAULT_CANCEL_TEXT: &str = "Cancel";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OkAction {
    #[default]
    Regular,
    Destructive,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CancelButton {
    #[default]
    Shown,
    Hidden,
}

#[derive(IntoElement)]
pub struct OkCancelButtonGroup {
    action: OkAction,
    ok_text: SharedString,
    cancel_text: SharedString,
    ok_availability: Availability,
    cancel_availability: Availability,
    cancel_button: CancelButton,
    default_focus: Option<FocusHandle>,
    on_ok: Option<ClickHandler>,
    on_cancel: Option<ClickHandler>,
}

impl OkCancelButtonGroup {
    pub const fn new() -> Self {
        Self {
            action: OkAction::Regular,
            ok_text: SharedString::new_static(DEFAULT_OK_TEXT),
            cancel_text: SharedString::new_static(DEFAULT_CANCEL_TEXT),
            ok_availability: Availability::Enabled,
            cancel_availability: Availability::Enabled,
            cancel_button: CancelButton::Shown,
            default_focus: None,
            on_ok: None,
            on_cancel: None,
        }
    }

    #[must_use]
    pub const fn action(mut self, action: OkAction) -> Self {
        self.action = action;
        self
    }

    #[must_use]
    pub fn ok_text(mut self, text: impl Into<SharedString>) -> Self {
        self.ok_text = text.into();
        self
    }

    #[must_use]
    pub fn cancel_text(mut self, text: impl Into<SharedString>) -> Self {
        self.cancel_text = text.into();
        self
    }

    #[must_use]
    pub const fn ok_availability(mut self, availability: Availability) -> Self {
        self.ok_availability = availability;
        self
    }

    #[must_use]
    pub const fn cancel_availability(mut self, availability: Availability) -> Self {
        self.cancel_availability = availability;
        self
    }

    #[must_use]
    pub const fn cancel_button(mut self, cancel_button: CancelButton) -> Self {
        self.cancel_button = cancel_button;
        self
    }

    #[must_use]
    pub fn default_focus(mut self, focus: &FocusHandle) -> Self {
        self.default_focus = Some(focus.clone());
        self
    }

    #[must_use]
    pub fn on_ok(mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_ok = Some(Box::new(handler));
        self
    }

    #[must_use]
    pub fn on_cancel(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_cancel = Some(Box::new(handler));
        self
    }
}

impl Default for OkCancelButtonGroup {
    fn default() -> Self {
        Self::new()
    }
}

impl RenderOnce for OkCancelButtonGroup {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = Theme::tokens(cx);
        let is_destructive = self.action == OkAction::Destructive;
        let (ok_kind, cancel_kind) = if is_destructive {
            (ButtonKind::Secondary, ButtonKind::Primary)
        } else {
            (ButtonKind::Primary, ButtonKind::Secondary)
        };
        let (ok_focus, cancel_focus) = if is_destructive {
            (None, self.default_focus)
        } else {
            (self.default_focus, None)
        };
        let ok = Button::new("dialog-ok", self.ok_text)
            .kind(ok_kind)
            .availability(self.ok_availability)
            .minimum_width(layout::DIALOG_FOOTER_BUTTON_MINIMUM_WIDTH)
            .when_some(ok_focus.as_ref(), Button::track_focus)
            .when_some(self.on_ok, Button::on_click);
        let cancel = (self.cancel_button == CancelButton::Shown).then(|| {
            Button::new("dialog-cancel", self.cancel_text)
                .kind(cancel_kind)
                .availability(self.cancel_availability)
                .minimum_width(layout::DIALOG_FOOTER_BUTTON_MINIMUM_WIDTH)
                .when_some(cancel_focus.as_ref(), Button::track_focus)
                .when_some(self.on_cancel, Button::on_click)
        });

        div()
            .flex()
            .flex_row()
            .justify_end()
            .gap(tokens.spacing_half)
            .child(ok)
            .children(cancel)
    }
}
