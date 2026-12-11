use desktop_github::endpoint_host;
use desktop_kit::{
    OkCancelButtonGroup, TextBox, Theme,
    icons::{custom, icon},
    tokens::{Tokens, accounts as metrics},
};
use desktop_state::{AuthenticationStep, Popup, SignInState, SignInStore};
use gpui_kit::{
    Animation, AnimationExt, AnyElement, App, AppContext, ClickEvent, Context, Entity, IntoElement,
    ParentElement, Render, SharedString, Styled, Subscription, Transformation, Window,
    base::input::InputState, div, percentage, prelude::FluentBuilder,
};

use crate::dialogs::{
    DialogShell, PopupDialog, action,
    parts::{dialog_error, enabled_when, paragraph, reference, words},
};

const ENDPOINT_PLACEHOLDER: &str = "https://example.ghe.com";
const BROWSER_EXPLANATION: &str = "Your browser will redirect you back to GitHub Desktop once you've signed in. If your browser asks for your permission to launch GitHub Desktop, please allow it.";

pub(crate) struct SignInDialog {
    shell: DialogShell,
    store: Option<Entity<SignInStore>>,
    endpoint: Entity<InputState>,
    _subscriptions: Vec<Subscription>,
}

fn spinner(tokens: &Tokens) -> impl IntoElement {
    icon(custom::SYNC_CLOCKWISE, metrics::SPINNER_HEIGHT)
        .flex_none()
        .ml(tokens.spacing)
        .text_color(tokens.text_color)
        .with_animation(
            "sign-in-spinner",
            Animation::new(metrics::SPINNER_PERIOD).repeat(),
            |icon, delta| icon.with_transformation(Transformation::rotate(percentage(delta))),
        )
}

fn title(text: &'static str, is_loading: bool, tokens: &Tokens) -> impl IntoElement {
    div()
        .flex()
        .flex_row()
        .items_center()
        .child(div().min_w_0().truncate().child(text))
        .when(is_loading, |title| title.child(spinner(tokens)))
}

fn expected_login(step: &AuthenticationStep, tokens: &Tokens) -> Option<impl IntoElement> {
    let login = step.expected_login.clone()?;
    Some(
        paragraph(tokens)
            .mb(tokens.spacing)
            .children(words("Sign in as"))
            .child(reference(login, tokens))
            .child("on")
            .child(reference(endpoint_host(&step.endpoint), tokens))
            .children(words("to continue.")),
    )
}

impl SignInDialog {
    pub(crate) fn new(popup: Popup, window: &mut Window, cx: &mut Context<'_, Self>) -> Self {
        let store = SignInStore::try_global(cx);
        let endpoint = cx.new(|cx| InputState::new(window, cx).placeholder(ENDPOINT_PLACEHOLDER));
        let mut subscriptions = vec![cx.observe(&endpoint, |_, _, cx| cx.notify())];
        if let Some(store) = &store {
            subscriptions.push(cx.observe(store, |this: &mut Self, store, cx| {
                if matches!(store.read(cx).state(), Some(SignInState::Success)) {
                    this.shell.dismiss(cx);
                }
                cx.notify();
            }));
        }
        Self {
            shell: DialogShell::new(popup, cx),
            store,
            endpoint,
            _subscriptions: subscriptions,
        }
    }

    fn state(&self, cx: &Context<'_, Self>) -> Option<SignInState> {
        self.store
            .as_ref()
            .and_then(|store| store.read(cx).state().cloned())
    }

    fn submit(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) {
        let Some(store) = self.store.clone() else {
            return;
        };
        match self.state(cx) {
            Some(SignInState::EndpointEntry { .. }) => {
                let address = self.endpoint.read(cx).value().trim().to_owned();
                if !address.is_empty() {
                    store.update(cx, |store, cx| store.set_endpoint(&address, cx));
                }
            }
            Some(SignInState::Authentication(step)) if !step.is_loading => {
                store.update(cx, SignInStore::authenticate_with_browser);
            }
            Some(SignInState::Authentication(_) | SignInState::Success) | None => {}
        }
    }

    fn dismissal(&self) -> impl Fn(&mut Window, &mut App) + 'static {
        let dismiss = self.shell.dismissal();
        let store = self.store.clone();
        move |window, cx| {
            if let Some(store) = &store {
                store.update(cx, SignInStore::reset);
            }
            dismiss(window, cx);
        }
    }

    fn cancellation(&self) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
        let dismiss = self.dismissal();
        move |_, window, cx| dismiss(window, cx)
    }

    fn endpoint_entry(&self, error: Option<String>, cx: &Context<'_, Self>) -> AnyElement {
        let tokens = Theme::tokens(cx);
        let can_continue = !self.endpoint.read(cx).value().trim().is_empty();
        let footer = OkCancelButtonGroup::new()
            .ok_text("Continue")
            .ok_availability(enabled_when(can_continue))
            .on_ok(cx.listener(|this, _: &ClickEvent, window, cx| this.submit(window, cx)))
            .on_cancel(self.cancellation());
        self.shell
            .dialog("sign-in", "Sign in")
            .width(metrics::SIGN_IN_DIALOG_WIDTH)
            .on_submit(action(cx, Self::submit))
            .on_dismissed(self.dismissal())
            .when_some(error, |dialog, error| {
                dialog.banner(dialog_error(error, tokens))
            })
            .child(TextBox::new("sign-in-endpoint", &self.endpoint).label("Enterprise address"))
            .footer(footer)
            .into_any_element()
    }

    fn authentication(&self, step: &AuthenticationStep, cx: &Context<'_, Self>) -> AnyElement {
        let tokens = Theme::tokens(cx);
        let footer = OkCancelButtonGroup::new()
            .ok_text("Continue with browser")
            .ok_availability(enabled_when(!step.is_loading))
            .on_ok(cx.listener(|this, _: &ClickEvent, window, cx| this.submit(window, cx)))
            .on_cancel(self.cancellation());
        let heading = "Sign in using your browser";
        self.shell
            .dialog("sign-in", SharedString::new_static(heading))
            .title_content(title(heading, step.is_loading, tokens))
            .width(metrics::SIGN_IN_DIALOG_WIDTH)
            .on_submit(action(cx, Self::submit))
            .on_dismissed(self.dismissal())
            .when_some(step.error.clone(), |dialog, error| {
                dialog.banner(dialog_error(error, tokens))
            })
            .children(expected_login(step, tokens))
            .child(div().child(BROWSER_EXPLANATION))
            .footer(footer)
            .into_any_element()
    }
}

impl PopupDialog for SignInDialog {
    fn shell_mut(&mut self) -> &mut DialogShell {
        &mut self.shell
    }

    fn focus_default(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if matches!(self.state(cx), Some(SignInState::EndpointEntry { .. })) {
            self.endpoint
                .update(cx, |endpoint, cx| endpoint.focus(window, cx));
        }
    }
}

impl Render for SignInDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        match self.state(cx) {
            Some(SignInState::EndpointEntry { error }) => self.endpoint_entry(error, cx),
            Some(SignInState::Authentication(step)) => self.authentication(&step, cx),
            Some(SignInState::Success) | None => div().into_any_element(),
        }
    }
}
