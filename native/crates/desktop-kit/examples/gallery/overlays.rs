use desktop_kit::{
    Button, DefaultAction, Dialog, DialogKind, DialogPresence, OkAction, OkCancelButtonGroup,
    Popover, Theme, TooltipDirection, TooltipExt,
};
use gpui_kit::{
    Context, InteractiveElement, IntoElement, ParentElement, Styled, WeakEntity, div, px,
};

use crate::{
    Gallery,
    section::{row, section},
};

const SELECT_WIDTH: f32 = 200.0;
const POPOVER_WIDTH: f32 = 260.0;

fn open_dialog(
    handle: &WeakEntity<Gallery>,
    kind: DialogKind,
) -> impl Fn(&gpui_kit::ClickEvent, &mut gpui_kit::Window, &mut gpui_kit::App) + 'static {
    let handle = handle.clone();
    move |_event, window, cx| {
        handle
            .update(cx, |gallery, cx| gallery.show_dialog(kind, window, cx))
            .ok();
    }
}

pub(crate) fn overlays(gallery: &Gallery, cx: &Context<'_, Gallery>) -> impl IntoElement {
    let tokens = Theme::tokens(cx);
    let handle = cx.entity().downgrade();
    let popover_handle = handle.clone();
    let popover = Popover::new("popover")
        .open(gallery.is_popover_open)
        .on_open_change(move |is_open, _window, cx| {
            popover_handle
                .update(cx, |gallery, cx| {
                    gallery.is_popover_open = is_open;
                    cx.notify();
                })
                .ok();
        })
        .trigger(|_is_open, _window, _cx| Button::new("popover-trigger", "Open popover"))
        .content(|_window, _cx| {
            div()
                .w(px(POPOVER_WIDTH))
                .child("Your branch is ahead of origin/main by 2 commits.")
        });

    section("Select, tooltip, popover and dialog", cx).child(
        row(cx)
            .items_end()
            .gap(tokens.spacing_double)
            .child(
                div()
                    .flex()
                    .w(px(SELECT_WIDTH))
                    .child(gallery.select.clone()),
            )
            .child(
                div()
                    .id("tooltip-host")
                    .child(Button::new("with-tooltip", "Hover for a tooltip"))
                    .with_tooltip(
                        "Fetch the latest changes from origin",
                        TooltipDirection::South,
                    ),
            )
            .child(popover)
            .child(
                Button::new("open-dialog", "Open dialog")
                    .on_click(open_dialog(&handle, DialogKind::Normal)),
            )
            .child(
                Button::new("open-warning", "Open warning")
                    .on_click(open_dialog(&handle, DialogKind::Warning)),
            ),
    )
}

pub(crate) fn dialog(gallery: &Gallery, cx: &Context<'_, Gallery>) -> impl IntoElement {
    let kind = gallery.dialog_kind;
    let presence = if gallery.is_dialog_open {
        DialogPresence::Open
    } else {
        DialogPresence::Closed
    };
    let close = {
        let handle = cx.entity().downgrade();
        move |_window: &mut gpui_kit::Window, cx: &mut gpui_kit::App| {
            handle
                .update(cx, |gallery, cx| {
                    gallery.is_dialog_open = false;
                    cx.notify();
                })
                .ok();
        }
    };
    let (title, message, action, ok_text, default_action) = match kind {
        DialogKind::Normal => (
            "Create a branch",
            "Your new branch will be based on your currently checked out branch.",
            OkAction::Regular,
            "Create branch",
            DefaultAction::Submit,
        ),
        DialogKind::Warning | DialogKind::Error => (
            "Discard changes",
            "Are you sure you want to discard all changes to README.md?",
            OkAction::Destructive,
            "Discard changes",
            DefaultAction::Dismiss,
        ),
    };
    let on_ok = close.clone();
    let on_cancel = close.clone();
    let on_submit = close.clone();

    Dialog::new("gallery-dialog", &gallery.dialog, title)
        .kind(kind)
        .presence(presence)
        .default_action(default_action)
        .on_submit(on_submit)
        .on_dismissed(close)
        .child(div().child(message))
        .footer(
            OkCancelButtonGroup::new()
                .action(action)
                .ok_text(ok_text)
                .on_ok(move |_event, window, cx| on_ok(window, cx))
                .on_cancel(move |_event, window, cx| on_cancel(window, cx)),
        )
}
