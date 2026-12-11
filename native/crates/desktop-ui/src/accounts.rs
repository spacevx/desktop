mod menus;

use desktop_github::{Account, sort_accounts_for_display};
use desktop_kit::{
    Avatar, Button, Theme,
    icons::{icon, octicons},
    style::{KitStyled, RingOffset},
    tokens::{Tokens, accounts as metrics, form},
};
use desktop_state::AccountsStore;
use gpui_kit::{
    AnyElement, App, ClickEvent, Context, Entity, FontWeight, InteractiveElement, IntoElement,
    ParentElement, Render, SharedString, Styled, Subscription, Window, base, div,
    prelude::FluentBuilder,
};

use self::menus::{show_account_menu, show_add_account_menu};

const EMPTY_MESSAGE: &str = "You are not signed in to any accounts.";
const DESCRIPTION: &str = "Sign in to GitHub.com or GitHub Enterprise to access your repositories.";

pub struct AccountsSettings {
    store: Option<Entity<AccountsStore>>,
    _subscription: Option<Subscription>,
}

fn semibold(tokens: &Tokens) -> FontWeight {
    FontWeight(f32::from(tokens.font_weight_semibold))
}

fn header(tokens: &Tokens) -> impl IntoElement {
    let add = Button::new("accounts-add", "Add account")
        .without_visible_label()
        .on_click(|_: &ClickEvent, window, cx| show_add_account_menu(window, cx))
        .child(
            icon(octicons::PLUS, metrics::ADD_ACCOUNT_ICON_HEIGHT)
                .text_color(tokens.secondary_button_text_color),
        )
        .child("Add account")
        .child(
            icon(octicons::TRIANGLE_DOWN, metrics::ADD_ACCOUNT_ICON_HEIGHT)
                .text_color(tokens.secondary_button_text_color),
        );
    div()
        .flex()
        .flex_row()
        .items_start()
        .gap(tokens.spacing)
        .mb(tokens.spacing)
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .text_size(tokens.font_size_md)
                        .font_weight(semibold(tokens))
                        .child("Accounts"),
                )
                .child(
                    div()
                        .mt(tokens.spacing_half)
                        .text_color(tokens.text_secondary_color)
                        .child(DESCRIPTION),
                ),
        )
        .child(add)
}

fn actions_button(index: usize, account: &Account, tokens: &'static Tokens) -> impl IntoElement {
    let target = account.clone();
    base::Button::new(("account-actions", index))
        .accessibility_label(format!("Actions for @{}", account.login))
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .p(tokens.spacing_half)
        .rounded(tokens.border_radius)
        .text_color(tokens.text_secondary_color)
        .hover(|style| style.bg(tokens.box_selected_background_color))
        .focus_visible(|style| {
            style.focus_ring(
                tokens,
                RingOffset::Outside(form::CONTROL_FOCUS_RING_OFFSET),
                tokens.background_color,
            )
        })
        .on_click(move |_: &ClickEvent, window, cx| {
            show_account_menu(target.clone(), window, cx);
        })
        .child(
            icon(
                octicons::KEBAB_HORIZONTAL,
                metrics::ACCOUNT_ACTIONS_ICON_HEIGHT,
            )
            .text_color(tokens.text_secondary_color),
        )
}

fn account_row(
    index: usize,
    account: &Account,
    store: &AccountsStore,
    tokens: &'static Tokens,
) -> AnyElement {
    let avatar = match store.avatar(account) {
        Some(image) => Avatar::new()
            .size(metrics::ACCOUNT_AVATAR_SIZE)
            .image(image),
        None => Avatar::new().size(metrics::ACCOUNT_AVATAR_SIZE),
    };
    let login = SharedString::from(format!("@{}", account.login));
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(tokens.spacing)
        .p(tokens.spacing)
        .when(index > 0, |row| {
            row.border_t(tokens.base_border.width)
                .border_color(tokens.base_border.color)
        })
        .child(avatar)
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .truncate()
                        .font_weight(semibold(tokens))
                        .child(account.friendly_name().to_owned()),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap(tokens.spacing_third)
                        .truncate()
                        .child(login)
                        .child("·")
                        .child(
                            div()
                                .text_color(tokens.text_secondary_color)
                                .child(account.host()),
                        ),
                ),
        )
        .child(actions_button(index, account, tokens))
        .into_any_element()
}

fn empty(tokens: &Tokens) -> AnyElement {
    div()
        .flex()
        .justify_center()
        .py(tokens.spacing_double)
        .px(tokens.spacing)
        .text_color(tokens.text_secondary_color)
        .child(EMPTY_MESSAGE)
        .into_any_element()
}

impl AccountsSettings {
    pub fn new(cx: &mut Context<'_, Self>) -> Self {
        let store = AccountsStore::try_global(cx);
        let subscription = store
            .as_ref()
            .map(|store| cx.observe(store, |_, _, cx| cx.notify()));
        Self {
            store,
            _subscription: subscription,
        }
    }

    fn rows(&self, tokens: &'static Tokens, cx: &App) -> Vec<AnyElement> {
        let Some(store) = self.store.as_ref().map(|store| store.read(cx)) else {
            return vec![empty(tokens)];
        };
        let accounts = sort_accounts_for_display(store.accounts());
        if accounts.is_empty() {
            return vec![empty(tokens)];
        }
        accounts
            .iter()
            .enumerate()
            .map(|(index, account)| account_row(index, account, store, tokens))
            .collect()
    }
}

impl Render for AccountsSettings {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let tokens = Theme::tokens(cx);
        div()
            .id("accounts-settings")
            .flex()
            .flex_col()
            .size_full()
            .p(tokens.spacing_double)
            .text_size(tokens.font_size)
            .text_color(tokens.text_color)
            .bg(tokens.background_color)
            .child(header(tokens))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .border(metrics::LIST_BORDER_WIDTH)
                    .border_color(tokens.base_border.color)
                    .rounded(tokens.border_radius)
                    .children(self.rows(tokens, cx)),
            )
    }
}
