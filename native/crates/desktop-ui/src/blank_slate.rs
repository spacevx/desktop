use desktop_kit::{
    Theme,
    icons::{IconSymbol, icon, octicons},
    illustrations::{self, illustration},
    style::{KitStyled, RingOffset},
    tokens::{Tokens, dialogs as metrics, form},
};
use desktop_state::{AppState, Popup};
use gpui_kit::{
    App, Context, Div, ExternalPaths, FontWeight, HighlightStyle, InteractiveElement, IntoElement,
    ParentElement, Pixels, Render, Size, Styled, StyledText, Window, base, div, relative,
};

const TITLE: &str = "Let's get started!";
const SUBTITLE: &str = "Add a repository to GitHub Desktop to start collaborating";
const TIP_EMPHASIS: &str = "ProTip!";
const TIP: &str =
    "ProTip! You can drag & drop an existing repository folder here to add it to Desktop";

#[derive(Clone, Copy)]
struct Action {
    id: &'static str,
    symbol: IconSymbol,
    title: &'static str,
    popup: fn() -> Popup,
}

const ACTIONS: [Action; 3] = [
    Action {
        id: "no-repositories-clone",
        symbol: octicons::REPO_CLONE,
        title: "Clone a repository from the Internet…",
        popup: || Popup::CloneRepository { url: None },
    },
    Action {
        id: "no-repositories-create",
        symbol: octicons::PLUS,
        title: "Create a New Repository on your local drive…",
        popup: || Popup::CreateRepository { path: None },
    },
    Action {
        id: "no-repositories-add",
        symbol: octicons::FILE_DIRECTORY,
        title: "Add an Existing Repository from your local drive…",
        popup: || Popup::AddExistingRepository { path: None },
    },
];

pub(crate) struct BlankSlate;

impl BlankSlate {
    pub(crate) const fn new(_window: &mut Window, _cx: &mut Context<'_, Self>) -> Self {
        Self
    }
}

fn show_popup(popup: Popup, cx: &mut App) {
    AppState::global(cx).update(cx, |state, cx| state.show_popup(popup, cx));
}

fn action_button(action: Action, tokens: &'static Tokens) -> base::Button {
    let hover_background = tokens.secondary_button_hover_background;
    let hover_border = tokens.secondary_button_hover_border_color;
    base::Button::new(action.id)
        .flex()
        .flex_row()
        .items_center()
        .w_full()
        .p(tokens.spacing)
        .border_1()
        .border_color(tokens.secondary_button_border_color)
        .rounded(tokens.button_border_radius)
        .bg(tokens.secondary_button_background)
        .text_color(tokens.secondary_button_text_color)
        .hover(|style| style.bg(hover_background).border_color(hover_border))
        .focus_visible(|style| {
            style.focus_ring(
                tokens,
                RingOffset::Outside(form::BUTTON_FOCUS_RING_OFFSET),
                tokens.background_color,
            )
        })
        .accessibility_label(action.title)
        .on_click(move |_event, _window, cx| show_popup((action.popup)(), cx))
        .child(
            icon(action.symbol, metrics::BLANK_SLATE_ACTION_ICON_HEIGHT)
                .my(tokens.spacing_half)
                .ml(tokens.spacing_half)
                .mr(tokens.spacing)
                .text_color(tokens.secondary_button_text_color),
        )
        .child(div().flex_1().min_w_0().child(action.title))
}

fn header(tokens: &Tokens) -> Div {
    div()
        .flex()
        .flex_col()
        .self_start()
        .mb(tokens.spacing_quad)
        .child(
            div()
                .text_size(tokens.font_size_xxl)
                .font_weight(FontWeight(f32::from(tokens.font_weight_light)))
                .child(TITLE),
        )
        .child(SUBTITLE)
}

fn drag_and_drop_tip(tokens: &Tokens) -> Div {
    let emphasis = HighlightStyle {
        font_weight: Some(FontWeight(f32::from(tokens.font_weight_semibold))),
        ..HighlightStyle::default()
    };
    div()
        .flex()
        .flex_row()
        .p(tokens.spacing_double)
        .border(metrics::BLANK_SLATE_TIP_BORDER_WIDTH)
        .border_dashed()
        .border_color(tokens.tip_box_border_color)
        .rounded(tokens.border_radius)
        .bg(tokens.tip_box_background_color)
        .child(
            icon(octicons::LIGHT_BULB, metrics::BLANK_SLATE_TIP_ICON_HEIGHT)
                .mr(tokens.spacing)
                .text_color(tokens.text_color),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(StyledText::new(TIP).with_highlights([(0..TIP_EMPHASIS.len(), emphasis)])),
        )
}

fn actions_pane(tokens: &'static Tokens) -> Div {
    let buttons = ACTIONS
        .into_iter()
        .map(|action| action_button(action, tokens));
    div()
        .flex()
        .flex_col()
        .flex_grow(1.0)
        .flex_shrink_0()
        .w(relative(metrics::BLANK_SLATE_PANE_FRACTION))
        .max_w(relative(metrics::BLANK_SLATE_PANE_FRACTION))
        .child(
            div()
                .flex()
                .flex_col()
                .flex_grow(1.0)
                .gap(tokens.spacing)
                .pb(tokens.spacing)
                .children(buttons),
        )
        .child(drag_and_drop_tip(tokens))
}

fn graphics(viewport: Size<Pixels>, tokens: &Tokens) -> [impl IntoElement; 2] {
    let top_image = illustrations::WELCOME_LEFT_TOP;
    let top_height = viewport.height * metrics::BLANK_SLATE_TOP_GRAPHIC_HEIGHT_FRACTION;
    let top = illustration(top_image)
        .absolute()
        .right(metrics::BLANK_SLATE_TOP_GRAPHIC_RIGHT)
        .top(metrics::BLANK_SLATE_TOP_GRAPHIC_TOP - tokens.win32_title_bar_height)
        .h(top_height)
        .w(top_image.width_for_height(top_height));
    let bottom_image = illustrations::WELCOME_LEFT_BOTTOM;
    let bottom_height = viewport.height * metrics::BLANK_SLATE_BOTTOM_GRAPHIC_HEIGHT_FRACTION;
    let bottom = illustration(bottom_image)
        .absolute()
        .right(tokens.spacing)
        .bottom(tokens.spacing)
        .h(bottom_height)
        .w(bottom_image.width_for_height(bottom_height));
    [top, bottom]
}

impl Render for BlankSlate {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let tokens = Theme::tokens(cx);
        div()
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .items_center()
            .overflow_hidden()
            .p(tokens.spacing * metrics::BLANK_SLATE_PADDING_SCALE)
            .on_drop(cx.listener(|_, dropped: &ExternalPaths, _, cx| {
                let paths = dropped.paths().to_vec();
                AppState::global(cx).update(cx, |state, cx| state.open_dropped_paths(paths, cx));
            }))
            .children(graphics(window.viewport_size(), tokens))
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_col()
                    .flex_grow(1.0)
                    .min_w_0()
                    .child(header(tokens))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_grow(1.0)
                            .flex_shrink_0()
                            .child(actions_pane(tokens)),
                    ),
            )
    }
}
