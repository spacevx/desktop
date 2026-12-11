use desktop_kit::{
    Button,
    illustrations::{EMPTY_NO_BRANCHES, illustration},
    style::KitStyled,
    tokens::{Tokens, branches as metrics, diff as keys},
};
use gpui_kit::{
    AnyElement, App, ClickEvent, Div, FontWeight, IntoElement, ParentElement, Styled, Window, div,
    relative,
};

const TITLE: &str = "Sorry, I can't find that branch";
const SUBTITLE: &str = "Do you want to create a new branch instead?";
const CREATE_LABEL: &str = "Create new branch";
const SHORTCUT: [&str; 3] = ["Ctrl", "Shift", "N"];

fn key(label: &'static str, tokens: &Tokens) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .min_w(tokens.font_size * keys::KEY_MINIMUM_WIDTH_EMS)
        .min_h(keys::KEY_MINIMUM_HEIGHT)
        .px(keys::KEY_PADDING_X)
        .py(keys::KEY_PADDING_Y)
        .bordered(tokens.base_border)
        .rounded(tokens.border_radius)
        .line_height(relative(keys::KEY_LINE_HEIGHT))
        .child(label)
}

fn protip(tokens: &Tokens) -> Div {
    let mut shortcut = div().flex().flex_row().items_center();
    for (index, label) in SHORTCUT.into_iter().enumerate() {
        if index > 0 {
            shortcut = shortcut.child("+");
        }
        shortcut = shortcut.child(key(label, tokens));
    }
    div()
        .flex()
        .flex_row()
        .flex_wrap()
        .justify_center()
        .items_center()
        .gap_x(tokens.spacing_third)
        .px(tokens.spacing_triple)
        .text_size(tokens.font_size_sm)
        .child("ProTip!")
        .child("Press")
        .child(shortcut)
        .children(
            "to quickly create a new branch from anywhere within the app"
                .split_whitespace()
                .map(ToOwned::to_owned),
        )
}

pub(super) fn no_branches(
    on_create: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    tokens: &Tokens,
) -> AnyElement {
    let image_width = metrics::NO_BRANCHES_WIDTH - tokens.spacing * 2.0;
    div()
        .flex()
        .flex_col()
        .flex_none()
        .items_center()
        .w(metrics::NO_BRANCHES_WIDTH)
        .my(tokens.spacing)
        .mx_auto()
        .p(tokens.spacing)
        .text_center()
        .child(
            illustration(EMPTY_NO_BRANCHES)
                .w(image_width)
                .h(EMPTY_NO_BRANCHES.height_for_width(image_width)),
        )
        .child(
            div()
                .font_weight(FontWeight(f32::from(tokens.font_weight_semibold)))
                .child(TITLE),
        )
        .child(
            div()
                .mx(tokens.spacing_double)
                .text_size(tokens.font_size_sm)
                .child(SUBTITLE),
        )
        .child(
            div().w_full().p(tokens.spacing_double).child(
                Button::new("create-new-branch", CREATE_LABEL)
                    .minimum_width(image_width - tokens.spacing_double * 2.0)
                    .on_click(on_create),
            ),
        )
        .child(protip(tokens))
        .into_any_element()
}
