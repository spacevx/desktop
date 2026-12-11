use desktop_kit::{RowContext, tokens::Tokens};
use gpui_kit::Rgba;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct RowColors {
    pub(crate) text: Rgba,
    pub(crate) secondary: Rgba,
}

impl RowColors {
    pub(crate) const fn of(context: RowContext, tokens: &Tokens) -> Self {
        match (context.is_selected, context.is_list_focused) {
            (true, true) => Self {
                text: tokens.box_selected_active_text_color,
                secondary: tokens.box_selected_active_text_color,
            },
            (true, false) => Self {
                text: tokens.box_selected_text_color,
                secondary: tokens.box_selected_text_color,
            },
            (false, _) => Self {
                text: tokens.text_color,
                secondary: tokens.text_secondary_color,
            },
        }
    }
}
