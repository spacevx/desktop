use desktop_kit::{
    Checkbox, RadioButton, RadioGroup, RadioSelection, Theme,
    illustrations::{Illustration, THEME_DARK, THEME_LIGHT, illustration},
    tokens::{Tokens, preferences as metrics},
};
use desktop_state::{ApplicationTheme, WorktreeDropdownVisibility};
use gpui_kit::{AnyElement, Context, Div, IntoElement, ParentElement, Styled, div};

use super::{
    dialog::PreferencesDialog,
    layout::{checkbox_value, heading, tab_content},
};

fn swatch_image(image: Illustration) -> impl IntoElement {
    let width = metrics::THEME_SWATCH_WIDTH;
    illustration(image)
        .w(width)
        .h(image.height_for_width(width))
}

fn swatch(theme: ApplicationTheme) -> AnyElement {
    match theme {
        ApplicationTheme::Light => swatch_image(THEME_LIGHT).into_any_element(),
        ApplicationTheme::Dark => swatch_image(THEME_DARK).into_any_element(),
        ApplicationTheme::System => {
            let width = metrics::THEME_SWATCH_WIDTH;
            let half = width / 2.0;
            let height = THEME_DARK.height_for_width(width);
            let dark_half = div()
                .absolute()
                .top_0()
                .left(half)
                .w(half)
                .h(height)
                .overflow_hidden()
                .child(
                    div()
                        .absolute()
                        .top_0()
                        .left(-half)
                        .child(swatch_image(THEME_DARK)),
                );
            div()
                .relative()
                .w(width)
                .h(height)
                .child(swatch_image(THEME_LIGHT))
                .child(dark_half)
                .into_any_element()
        }
    }
}

fn row(tokens: &Tokens) -> Div {
    div().flex().flex_row().gap(tokens.spacing).w_full()
}

impl PreferencesDialog {
    fn select_theme(&mut self, theme: ApplicationTheme, cx: &mut Context<'_, Self>) {
        self.draft.appearance.theme = theme;
        self.preview_appearance(cx);
        cx.notify();
    }

    fn theme_selector(&self, cx: &Context<'_, Self>) -> RadioGroup {
        let selected = self.draft.appearance.theme;
        ApplicationTheme::ALL.iter().copied().enumerate().fold(
            RadioGroup::new("theme-selector").horizontal(),
            |group, (index, theme)| {
                let selection = if theme == selected {
                    RadioSelection::Selected
                } else {
                    RadioSelection::Unselected
                };
                group.button(
                    RadioButton::new(("theme", index), theme.label())
                        .selection(selection)
                        .preview(swatch(theme))
                        .on_select(Self::callback(cx, move |this, cx| {
                            this.select_theme(theme, cx);
                        })),
                )
            },
        )
    }

    fn formatting(&self, cx: &Context<'_, Self>) -> Div {
        let tokens = Theme::tokens(cx);
        let formats = &self.controls.formats;
        let absolute = Checkbox::new(
            "prefer-absolute-dates",
            "Prefer absolute dates over relative",
        )
        .value(checkbox_value(self.draft.formatting.prefers_absolute_dates))
        .on_change(Self::toggle(cx, |this, is_on| {
            this.draft.formatting.prefers_absolute_dates = is_on;
        }));
        div()
            .flex()
            .flex_col()
            .mt(tokens.spacing)
            .child(heading("Formatting", tokens))
            .child(
                row(tokens)
                    .mb(tokens.spacing)
                    .child(formats.date_format.clone())
                    .child(formats.time_format.clone()),
            )
            .child(formats.number_format.clone())
            .child(div().my(tokens.spacing).child(absolute))
    }

    fn miscellaneous(&self, cx: &Context<'_, Self>) -> Div {
        let tokens = Theme::tokens(cx);
        let is_always = self.draft.appearance.worktree_list == WorktreeDropdownVisibility::Always;
        let worktrees = Checkbox::new("always-show-worktree-list", "Always show worktree list")
            .value(checkbox_value(is_always))
            .on_change(Self::toggle(cx, |this, is_on| {
                this.draft.appearance.worktree_list = if is_on {
                    WorktreeDropdownVisibility::Always
                } else {
                    WorktreeDropdownVisibility::WhenSeveral
                };
            }));
        div()
            .flex()
            .flex_col()
            .child(heading("Miscellaneous", tokens))
            .child(self.controls.formats.tab_size.clone())
            .child(div().mt(tokens.spacing).child(worktrees))
    }

    pub(super) fn render_appearance(&self, cx: &Context<'_, Self>) -> Div {
        let tokens = Theme::tokens(cx);
        tab_content(tokens)
            .child(heading("Theme", tokens))
            .child(
                div()
                    .mx(-tokens.spacing_half)
                    .child(self.theme_selector(cx)),
            )
            .child(self.formatting(cx))
            .child(self.miscellaneous(cx))
    }
}
