use desktop_kit::{
    LinkButton,
    icons::{icon, octicons},
    tokens::{Tokens, commits as metrics},
};
use desktop_state::RepositoryState;
use gpui_kit::{
    AnyElement, Entity, FontWeight, InteractiveElement, IntoElement, ParentElement, Role,
    SharedString, StatefulInteractiveElement, Styled, div,
};

const LEADING: &str = "Your changes will modify your";
const EMPHASIZED: &str = "most recent";
const EMPHASIZED_LAST: &str = "commit";
const PERIOD: &str = ".";
const STOP_AMENDING: &str = "Stop amending";
const TRAILING: &str = "to make these changes as a new commit.";
const NOTICE_LABEL: &str = "Your changes will modify your most recent commit.";

fn words(text: &'static str) -> impl Iterator<Item = SharedString> {
    text.split_whitespace().map(SharedString::new_static)
}

fn icon_row(tokens: &Tokens) -> impl IntoElement {
    div()
        .relative()
        .flex()
        .justify_center()
        .h(metrics::COMMIT_WARNING_ICON_ROW_HEIGHT)
        .child(
            div()
                .absolute()
                .left_0()
                .right_0()
                .top(tokens.spacing)
                .border_b(tokens.base_border.width)
                .border_color(tokens.base_border.color),
        )
        .child(
            div()
                .relative()
                .p(metrics::COMMIT_WARNING_ICON_BORDER_WIDTH)
                .mx(tokens.spacing_half)
                .bg(tokens.box_alt_background_color)
                .child(
                    icon(octicons::INFO, metrics::COMMIT_WARNING_ICON_HEIGHT)
                        .text_color(tokens.dialog_information_color),
                ),
        )
}

fn message(repository: &Entity<RepositoryState>, tokens: &Tokens) -> impl IntoElement {
    let repository = repository.clone();
    let stop = LinkButton::new("stop-amending", STOP_AMENDING).on_click(move |_, _, cx| {
        repository.update(cx, RepositoryState::stop_amending);
    });
    let plain = |text| words(text).map(|word| div().child(word).into_any_element());
    let bold = |word| {
        div()
            .font_weight(FontWeight::BOLD)
            .text_color(tokens.text_color)
            .child(word)
    };
    let emphasized = words(EMPHASIZED).map(|word| bold(word).into_any_element());
    let emphasized_last = div()
        .flex()
        .child(bold(SharedString::new_static(EMPHASIZED_LAST)))
        .child(PERIOD);
    div()
        .flex()
        .flex_row()
        .flex_wrap()
        .justify_center()
        .gap_x(tokens.spacing_third)
        .text_color(tokens.text_secondary_color)
        .children(plain(LEADING))
        .children(emphasized)
        .child(emphasized_last)
        .child(stop)
        .children(plain(TRAILING))
}

pub(super) fn notice(repository: &Entity<RepositoryState>, tokens: &Tokens) -> AnyElement {
    div()
        .id("amend-commit-notice")
        .role(Role::Group)
        .aria_label(NOTICE_LABEL)
        .flex()
        .flex_col()
        .flex_none()
        .mt(tokens.spacing_half)
        .bg(tokens.box_alt_background_color)
        .child(icon_row(tokens))
        .child(message(repository, tokens))
        .into_any_element()
}
