use desktop_kit::{
    Availability, Button, ButtonKind, ButtonSize, Checkbox, CheckboxValue, LinkButton, RadioButton,
    RadioGroup, RadioSelection, TextArea, TextBox, Theme,
    icons::{icon, octicons},
};
use gpui_kit::{Context, IntoElement, ParentElement, Styled, div, px};

use crate::{
    Gallery,
    section::{row, section},
};

const RADIO_LABELS: [&str; 3] = ["Merge commit", "Squash and merge", "Rebase"];
const FIELD_WIDTH: f32 = 300.0;
const LINK_ICON_HEIGHT: u16 = 12;

pub(crate) fn buttons(cx: &Context<'_, Gallery>) -> impl IntoElement {
    let tokens = Theme::tokens(cx);
    section("Buttons", cx).child(
        row(cx)
            .child(Button::new("primary", "Commit to main").kind(ButtonKind::Primary))
            .child(Button::new("secondary", "Cancel"))
            .child(
                Button::new("primary-disabled", "Commit to main")
                    .kind(ButtonKind::Primary)
                    .availability(Availability::Disabled),
            )
            .child(Button::new("secondary-disabled", "Cancel").availability(Availability::Disabled))
            .child(Button::new("small", "Small").size(ButtonSize::Small))
            .child(
                LinkButton::new("link", "Learn more")
                    .uri("https://docs.github.com/desktop")
                    .child(
                        icon(octicons::LINK_EXTERNAL, LINK_ICON_HEIGHT)
                            .text_color(tokens.link_button_color),
                    ),
            )
            .child(
                LinkButton::new("link-disabled", "Disabled link")
                    .availability(Availability::Disabled),
            ),
    )
}

fn live_checkbox(gallery: &Gallery, cx: &Context<'_, Gallery>) -> Checkbox {
    let handle = cx.entity().downgrade();
    Checkbox::new("checkbox", "Show whitespace changes")
        .value(gallery.checkbox)
        .on_change(move |value, _window, cx| {
            handle
                .update(cx, |gallery, cx| {
                    gallery.checkbox = value;
                    cx.notify();
                })
                .ok();
        })
}

fn live_radios(gallery: &Gallery, cx: &Context<'_, Gallery>) -> RadioGroup {
    let handle = cx.entity().downgrade();
    let mut radios = RadioGroup::new("merge-method");
    for (index, label) in RADIO_LABELS.into_iter().enumerate() {
        let handle = handle.clone();
        let selection = if index == gallery.radio {
            RadioSelection::Selected
        } else {
            RadioSelection::Unselected
        };
        radios = radios.button(
            RadioButton::new(("radio", index), label)
                .selection(selection)
                .on_select(move |_window, cx| {
                    handle
                        .update(cx, |gallery, cx| {
                            gallery.radio = index;
                            cx.notify();
                        })
                        .ok();
                }),
        );
    }
    radios
}

pub(crate) fn toggles(gallery: &Gallery, cx: &Context<'_, Gallery>) -> impl IntoElement {
    let tokens = Theme::tokens(cx);
    section("Checkboxes and radio buttons", cx).child(
        row(cx)
            .items_start()
            .gap(tokens.spacing_quad)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(tokens.spacing_half)
                    .child(live_checkbox(gallery, cx))
                    .child(Checkbox::new("checkbox-off", "Unchecked"))
                    .child(Checkbox::new("checkbox-mixed", "Mixed").value(CheckboxValue::Mixed))
                    .child(
                        Checkbox::new("checkbox-disabled", "Disabled")
                            .value(CheckboxValue::On)
                            .availability(Availability::Disabled),
                    ),
            )
            .child(live_radios(gallery, cx))
            .child(
                RadioGroup::new("described")
                    .button(
                        RadioButton::new("described-first", "Use my global Git config")
                            .description("octocat <octocat@github.com>")
                            .selection(RadioSelection::Selected),
                    )
                    .button(
                        RadioButton::new("described-second", "Use a local Git config")
                            .description("Applies to this repository only")
                            .availability(Availability::Disabled),
                    ),
            ),
    )
}

pub(crate) fn text_fields(gallery: &Gallery, cx: &Context<'_, Gallery>) -> impl IntoElement {
    let tokens = Theme::tokens(cx);
    section("Text fields", cx).child(
        row(cx)
            .items_start()
            .gap(tokens.spacing_double)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(tokens.spacing)
                    .w(px(FIELD_WIDTH))
                    .child(TextBox::new("summary", &gallery.summary).label("Name"))
                    .child(TextBox::new("read-only", &gallery.read_only).label("Local path")),
            )
            .child(
                div()
                    .flex()
                    .w(px(FIELD_WIDTH))
                    .child(TextArea::new("description", &gallery.description).label("Description")),
            ),
    )
}
