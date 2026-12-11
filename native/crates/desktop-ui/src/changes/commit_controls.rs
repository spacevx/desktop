use desktop_kit::{
    Availability, Button, ButtonKind, TooltipDirection, TooltipExt,
    icons::{icon, octicons},
    tokens::{Tokens, changes as layout, form},
};
use desktop_state::{CommitBlocker, CommitButtonLabel, CommitForm};
use gpui_kit::{
    Animation, AnimationExt, App, ClickEvent, Div, FontWeight, HighlightStyle, InteractiveElement,
    IntoElement, ParentElement, Role, Stateful, StatefulInteractiveElement, Styled, StyledText,
    Transformation, Window, div, percentage, prelude::FluentBuilder, relative,
};

const LENGTH_HINT_LABEL: &str = "Open Summary Length Info";
const LENGTH_HINT_TOOLTIP: &str = "Great commit summaries contain fewer than 50 characters\nPlace extra information in the description field.";
const OPTIONS_LABEL: &str = "Configure commit options";
const HINT_EDGE_COUNT: f32 = 2.0;

pub(super) fn length_hint(tokens: &Tokens) -> impl IntoElement {
    div()
        .id("summary-length-hint")
        .aria_label(LENGTH_HINT_LABEL)
        .absolute()
        .top(layout::LENGTH_HINT_EDGE_DISTANCE)
        .right_0()
        .mr(layout::LENGTH_HINT_EDGE_DISTANCE)
        .w(layout::LENGTH_HINT_WIDTH)
        .h(tokens.text_field_height - layout::LENGTH_HINT_EDGE_DISTANCE * HINT_EDGE_COUNT)
        .flex()
        .justify_center()
        .items_center()
        .child(
            icon(octicons::LIGHT_BULB, layout::LENGTH_HINT_ICON_HEIGHT)
                .text_color(tokens.text_color),
        )
        .with_tooltip(LENGTH_HINT_TOOLTIP, TooltipDirection::South)
}

fn options_button(tokens: &Tokens) -> impl IntoElement {
    div()
        .id("commit-options")
        .role(Role::Button)
        .aria_label(OPTIONS_LABEL)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .w(layout::ACTION_BUTTON_WIDTH)
        .h(layout::ACTION_BUTTON_HEIGHT)
        .opacity(form::DISABLED_OPACITY)
        .child(
            icon(octicons::GEAR, layout::ACTION_ICON_HEIGHT)
                .text_color(tokens.text_secondary_color),
        )
        .with_tooltip(OPTIONS_LABEL, TooltipDirection::North)
}

pub(super) fn action_bar(form: &CommitForm, tokens: &Tokens) -> Stateful<Div> {
    let background = if form.is_committing() {
        tokens.box_alt_background_color
    } else {
        tokens.box_background_color
    };
    div()
        .id("commit-action-bar")
        .flex()
        .flex_row()
        .flex_none()
        .p(tokens.spacing)
        .bg(background)
        .child(options_button(tokens))
}

fn spinner(tokens: &Tokens) -> impl IntoElement {
    icon(octicons::SYNC, layout::COMMIT_SPINNER_HEIGHT)
        .mr(tokens.spacing_half)
        .text_color(tokens.button_text_color)
        .with_animation(
            "commit-spinner",
            Animation::new(layout::COMMIT_SPINNER_PERIOD).repeat(),
            |icon, delta| icon.with_transformation(Transformation::rotate(percentage(delta))),
        )
}

fn button_text(label: &CommitButtonLabel) -> StyledText {
    let text = StyledText::new(label.text());
    if label.branch.is_none() {
        return text;
    }
    let bold = HighlightStyle {
        font_weight: Some(FontWeight::BOLD),
        ..HighlightStyle::default()
    };
    text.with_highlights([(label.action.len()..label.text().len(), bold)])
}

fn button_content(form: &CommitForm, tokens: &Tokens) -> impl IntoElement {
    div()
        .flex()
        .flex_row()
        .items_center()
        .min_w_0()
        .when(form.is_committing(), |content| {
            content.child(spinner(tokens))
        })
        .child(
            div()
                .truncate()
                .line_height(relative(form::LINE_HEIGHT))
                .child(button_text(&form.button_label())),
        )
}

const fn frame_id(blocker: Option<CommitBlocker>) -> &'static str {
    match blocker {
        None => "commit-button-frame",
        Some(CommitBlocker::MissingSummary) => "commit-button-frame-missing-summary",
        Some(CommitBlocker::NoIncludedFile) => "commit-button-frame-no-included-file",
        Some(CommitBlocker::Committing) => "commit-button-frame-committing",
    }
}

pub(super) fn commit_button(
    form: &CommitForm,
    on_commit: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    tokens: &Tokens,
) -> impl IntoElement {
    let availability = if form.can_commit() {
        Availability::Enabled
    } else {
        Availability::Disabled
    };
    let button = Button::new("commit-button", form.button_label().text())
        .kind(ButtonKind::Primary)
        .without_visible_label()
        .availability(availability)
        .on_click(on_commit)
        .child(button_content(form, tokens));
    div()
        .id(frame_id(form.blocker()))
        .flex()
        .flex_col()
        .mt(tokens.spacing)
        .child(button)
        .when_some(form.blocker(), |frame, blocker| {
            frame.with_tooltip(blocker.message(), TooltipDirection::North)
        })
}
