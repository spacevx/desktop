use desktop_kit::{
    Avatar, Banner, TabBar, TabBarKind, Theme,
    icons::{icon, octicons},
};
use gpui_kit::{Context, IntoElement, ParentElement, Styled, WeakEntity, div, px};

use crate::{
    Gallery,
    section::{row, section},
};

const BANNER_ICON_HEIGHT: u16 = 16;
const TAB_BAR_WIDTH: f32 = 365.0;
const LARGE_AVATAR_SIZE: u16 = 32;

fn select(
    handle: &WeakEntity<Gallery>,
    assign: fn(&mut Gallery, usize),
) -> impl Fn(usize, &mut gpui_kit::Window, &mut gpui_kit::App) + 'static {
    let handle = handle.clone();
    move |index, _window, cx| {
        handle
            .update(cx, |gallery, cx| {
                assign(gallery, index);
                cx.notify();
            })
            .ok();
    }
}

pub(crate) fn banner(gallery: &Gallery, cx: &Context<'_, Gallery>) -> impl IntoElement {
    let tokens = Theme::tokens(cx);
    let handle = cx.entity().downgrade();
    Banner::new("successful")
        .presence(gallery.banner)
        .on_dismissed(move |_event, _window, cx| {
            handle
                .update(cx, |gallery, cx| {
                    gallery.banner = desktop_kit::BannerPresence::Dismissed;
                    cx.notify();
                })
                .ok();
        })
        .child(
            div()
                .flex()
                .items_center()
                .gap(tokens.spacing)
                .child(icon(octicons::CHECK, BANNER_ICON_HEIGHT).text_color(tokens.color_new))
                .child("Successfully merged main into feature-branch"),
        )
}

pub(crate) fn tab_bars(gallery: &Gallery, cx: &Context<'_, Gallery>) -> impl IntoElement {
    let tokens = Theme::tokens(cx);
    let handle = cx.entity().downgrade();
    section("Tab bars", cx).child(
        row(cx)
            .items_start()
            .gap(tokens.spacing_double)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(tokens.spacing)
                    .w(px(TAB_BAR_WIDTH))
                    .child(
                        TabBar::new("tabs")
                            .selected_index(gallery.tab)
                            .on_tab_clicked(select(&handle, |gallery, index| gallery.tab = index))
                            .tab("Changes")
                            .tab("History"),
                    )
                    .child(
                        TabBar::new("switch")
                            .kind(TabBarKind::Switch)
                            .selected_index(gallery.switch)
                            .on_tab_clicked(select(&handle, |gallery, index| {
                                gallery.switch = index;
                            }))
                            .tab("Branches")
                            .tab("Pull requests"),
                    ),
            )
            .child(
                TabBar::new("vertical")
                    .kind(TabBarKind::Vertical)
                    .selected_index(gallery.vertical_tab)
                    .on_tab_clicked(select(&handle, |gallery, index| {
                        gallery.vertical_tab = index;
                    }))
                    .tab("Accounts")
                    .tab("Integrations")
                    .tab("Git"),
            ),
    )
}

pub(crate) fn avatars(cx: &Context<'_, Gallery>) -> impl IntoElement {
    section("Avatars", cx).child(
        row(cx)
            .child(Avatar::new())
            .child(Avatar::new().size(LARGE_AVATAR_SIZE)),
    )
}
