use std::rc::Rc;

use desktop_git::MergeMethod;
use desktop_kit::{
    Availability, Popover, PopoverPlacement, Theme,
    icons::{icon, octicons},
    style::{KitStyled, RingOffset},
    tokens::{Tokens, form, merge as metrics},
};
use gpui_kit::{
    App, Edges, InteractiveElement, IntoElement, ParentElement, Pixels, RenderOnce, Styled, Window,
    base, div, prelude::FluentBuilder,
};

const DROPDOWN_LABEL: &str = "Merge options";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum MergeOption {
    Merge(MergeMethod),
    Rebase,
}

impl MergeOption {
    const ALL: [Self; 3] = [
        Self::Merge(MergeMethod::MergeCommit),
        Self::Merge(MergeMethod::Squash),
        Self::Rebase,
    ];

    pub(super) const fn label(self) -> &'static str {
        match self {
            Self::Merge(MergeMethod::MergeCommit) => "Create a merge commit",
            Self::Merge(MergeMethod::Squash) => "Squash and merge",
            Self::Rebase => "Rebase",
        }
    }

    const fn description(self) -> &'static str {
        match self {
            Self::Merge(MergeMethod::MergeCommit) => {
                "The commits from the selected branch will be added to the current branch via a merge commit."
            }
            Self::Merge(MergeMethod::Squash) => {
                "The commits in the selected branch will be combined into one commit in the current branch."
            }
            Self::Rebase => {
                "The commits from the selected branch will be rebased and added to the current branch."
            }
        }
    }

    const fn availability(self) -> Availability {
        match self {
            Self::Merge(_) => Availability::Enabled,
            Self::Rebase => Availability::Disabled,
        }
    }

    const fn id(self) -> &'static str {
        match self {
            Self::Merge(MergeMethod::MergeCommit) => "merge-option-merge",
            Self::Merge(MergeMethod::Squash) => "merge-option-squash",
            Self::Rebase => "merge-option-rebase",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum OptionsPopover {
    #[default]
    Closed,
    Open,
}

type StartHandler = Rc<dyn Fn(&mut Window, &mut App)>;
type MethodHandler = Rc<dyn Fn(MergeMethod, &mut Window, &mut App)>;
type OpenHandler = Rc<dyn Fn(OptionsPopover, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub(super) struct MergeButton {
    pub(super) method: MergeMethod,
    pub(super) availability: Availability,
    pub(super) options: OptionsPopover,
    pub(super) on_start: StartHandler,
    pub(super) on_method: MethodHandler,
    pub(super) on_options: OpenHandler,
}

fn option_row(
    option: MergeOption,
    checked: MergeMethod,
    on_method: MethodHandler,
    tokens: &Tokens,
) -> impl IntoElement + use<> {
    let is_enabled = option.availability().is_enabled();
    let is_checked = option == MergeOption::Merge(checked);
    let hover = tokens.list_item_hover_background_color;
    base::Button::new(option.id())
        .disabled(!is_enabled)
        .relative()
        .flex()
        .flex_col()
        .items_start()
        .w_full()
        .py(tokens.spacing)
        .pr(tokens.spacing_double)
        .pl(tokens.spacing_triple)
        .border_b(metrics::DROPDOWN_OPTIONS_BORDER_WIDTH)
        .border_color(tokens.box_border_color)
        .accessibility_label(option.label())
        .when(is_enabled, |row| row.hover(move |style| style.bg(hover)))
        .styles(|styles| styles.disabled(|style| style.opacity(form::DISABLED_OPACITY)))
        .when(is_checked, |row| {
            row.child(
                icon(octicons::CHECK, metrics::DROPDOWN_OPTION_CHECK_HEIGHT)
                    .absolute()
                    .left(tokens.spacing)
                    .top(tokens.spacing)
                    .text_color(tokens.text_color),
            )
        })
        .child(div().child(option.label()))
        .child(
            div()
                .text_size(tokens.font_size_sm)
                .text_color(tokens.text_secondary_color)
                .child(option.description()),
        )
        .on_click(move |_event, window, cx| {
            if let MergeOption::Merge(method) = option {
                on_method(method, window, cx);
            }
        })
}

fn invoke_button(
    method: MergeMethod,
    availability: Availability,
    on_start: StartHandler,
    tokens: &'static Tokens,
) -> impl IntoElement {
    let is_enabled = availability.is_enabled();
    let hover = tokens.button_hover_background;
    base::Button::new("merge-invoke-button")
        .disabled(!is_enabled)
        .flex()
        .flex_1()
        .items_center()
        .justify_center()
        .h(metrics::DROPDOWN_BUTTON_HEIGHT)
        .px(tokens.spacing)
        .border_1()
        .border_color(tokens.button_background)
        .rounded_l(tokens.button_border_radius)
        .bg(tokens.button_background)
        .text_color(tokens.button_text_color)
        .when(is_enabled, |button| {
            button.hover(move |style| style.bg(hover))
        })
        .focus_visible(|style| {
            style.focus_ring(
                tokens,
                RingOffset::Outside(form::BUTTON_FOCUS_RING_OFFSET),
                tokens.background_color,
            )
        })
        .styles(|styles| styles.disabled(|style| style.opacity(form::DISABLED_OPACITY)))
        .accessibility_label(MergeOption::Merge(method).label())
        .child(MergeOption::Merge(method).label())
        .on_click(move |_event, window, cx| on_start(window, cx))
}

fn dropdown_trigger(tokens: &'static Tokens) -> impl IntoElement {
    let hover = tokens.button_hover_background;
    base::Button::new("merge-dropdown-button")
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .h(metrics::DROPDOWN_BUTTON_HEIGHT)
        .p(tokens.spacing_half)
        .border_1()
        .border_color(tokens.button_background)
        .rounded_r(tokens.button_border_radius)
        .bg(tokens.button_background)
        .text_color(tokens.button_text_color)
        .hover(move |style| style.bg(hover))
        .focus_visible(|style| {
            style.focus_ring(
                tokens,
                RingOffset::Outside(form::BUTTON_FOCUS_RING_OFFSET),
                tokens.background_color,
            )
        })
        .accessibility_label(DROPDOWN_LABEL)
        .child(
            icon(octicons::TRIANGLE_DOWN, metrics::DROPDOWN_ARROW_HEIGHT)
                .text_color(tokens.button_text_color),
        )
}

impl RenderOnce for MergeButton {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = Theme::tokens(cx);
        let method = self.method;
        let on_method = Rc::clone(&self.on_method);
        let on_options = Rc::clone(&self.on_options);
        let options_width = metrics::CHOOSE_BRANCH_DIALOG_WIDTH - tokens.spacing_double * 2.0;
        let dropdown =
            Popover::new("merge-options-popover")
                .placement(PopoverPlacement::AboveEnd)
                .offset(Pixels::ZERO)
                .content_padding(Edges::all(Pixels::ZERO))
                .open(self.options == OptionsPopover::Open)
                .on_open_change(move |is_open, window, cx| {
                    let options = if is_open {
                        OptionsPopover::Open
                    } else {
                        OptionsPopover::Closed
                    };
                    on_options(options, window, cx);
                })
                .trigger(move |_is_open, _window, cx| dropdown_trigger(Theme::tokens(cx)))
                .content(move |_window, cx| {
                    let tokens = Theme::tokens(cx);
                    div()
                        .flex()
                        .flex_col()
                        .w(options_width)
                        .bg(tokens.box_alt_background_color)
                        .children(MergeOption::ALL.into_iter().map(|option| {
                            option_row(option, method, Rc::clone(&on_method), tokens)
                        }))
                });
        div()
            .flex()
            .flex_row()
            .w_full()
            .child(invoke_button(
                method,
                self.availability,
                self.on_start,
                tokens,
            ))
            .child(dropdown)
    }
}
