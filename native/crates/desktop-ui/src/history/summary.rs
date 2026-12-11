use desktop_kit::{
    Availability, LinkButton, TooltipDirection, TooltipExt,
    icons::{icon, octicons},
    style::{KitStyled, RingOffset},
    tokens::{Tokens, form, history as layout, typography},
};
use desktop_state::{
    CommitAuthor, HistoryState, attribution, avatar_users, commits_in_diff_label, summary_text,
    unreachable_commits_label, wrap_commit_message,
};
use gpui_kit::{
    AnyElement, App, ClickEvent, Div, FontWeight, InteractiveElement, IntoElement, ParentElement,
    SharedString, StatefulInteractiveElement, Styled, Window, base, div, prelude::FluentBuilder,
};

use super::summary_meta::{MetaHandlers, meta};

const EXPAND_LABEL: &str = "Expand commit details";
const COLLAPSE_LABEL: &str = "Collapse commit details";
const EXPAND_TOOLTIP: &str = "Expand";
const COLLAPSE_TOOLTIP: &str = "Collapse";
const SHOWING_CHANGES_FROM: &str = "Showing changes from";
const NOT_INCLUDED: &str = "not included.";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Expansion {
    #[default]
    Collapsed,
    Expanded,
}

impl Expansion {
    pub(super) const fn toggled(self) -> Self {
        match self {
            Self::Collapsed => Self::Expanded,
            Self::Expanded => Self::Collapsed,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct SingleCommit {
    pub(super) summary: SharedString,
    pub(super) is_summary_empty: bool,
    pub(super) body: SharedString,
    pub(super) authors: Vec<CommitAuthor>,
    pub(super) attribution: SharedString,
    pub(super) sha: SharedString,
    pub(super) short_sha: SharedString,
    pub(super) tags: Option<SharedString>,
    pub(super) lines_added: usize,
    pub(super) lines_deleted: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum SummaryModel {
    Single(SingleCommit),
    Range {
        in_diff: SharedString,
        unreachable: Option<SharedString>,
    },
}

impl SummaryModel {
    pub(super) fn of(history: &HistoryState) -> Option<Self> {
        let selection = history.selection();
        let commits = history.selected_commits();
        match commits.as_slice() {
            [] => None,
            [commit] => {
                let authors = avatar_users(commit);
                let message = wrap_commit_message(summary_text(commit), &commit.body);
                let changeset = selection.changeset();
                Some(Self::Single(SingleCommit {
                    is_summary_empty: commit.summary.is_empty(),
                    summary: message.summary.into(),
                    body: message.body.into(),
                    attribution: attribution(&authors).into(),
                    authors,
                    sha: commit.sha.as_str().to_owned().into(),
                    short_sha: commit.short_sha.clone().into(),
                    tags: (!commit.tags.is_empty()).then(|| commit.tags.join(", ").into()),
                    lines_added: changeset.lines_added,
                    lines_deleted: changeset.lines_deleted,
                }))
            }
            [_, _, ..] => {
                let unreachable = selection.unreachable_count();
                let in_diff = commits.len().saturating_sub(unreachable);
                Some(Self::Range {
                    in_diff: commits_in_diff_label(in_diff).into(),
                    unreachable: (unreachable > 0)
                        .then(|| unreachable_commits_label(unreachable).into()),
                })
            }
        }
    }
}

pub(super) type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

pub(super) struct SummaryHandlers {
    pub(super) on_toggle: ClickHandler,
    pub(super) meta: MetaHandlers,
}

fn expander(
    expansion: Expansion,
    on_toggle: ClickHandler,
    tokens: &'static Tokens,
) -> impl IntoElement {
    let (label, tooltip, symbol) = match expansion {
        Expansion::Collapsed => (EXPAND_LABEL, EXPAND_TOOLTIP, octicons::UNFOLD),
        Expansion::Expanded => (COLLAPSE_LABEL, COLLAPSE_TOOLTIP, octicons::FOLD),
    };
    div()
        .id("commit-summary-expander-frame")
        .flex_none()
        .ml(tokens.spacing)
        .child(
            base::Button::new("commit-summary-expander")
                .accessibility_label(label)
                .flex()
                .items_center()
                .text_color(tokens.text_color)
                .focus_visible(|style| {
                    style.focus_ring(
                        tokens,
                        RingOffset::Outside(form::BUTTON_FOCUS_RING_OFFSET),
                        tokens.background_color,
                    )
                })
                .on_click(move |event, window, cx| on_toggle(event, window, cx))
                .child(icon(symbol, layout::META_ICON_HEIGHT).text_color(tokens.text_color)),
        )
        .with_tooltip(tooltip, TooltipDirection::South)
}

fn title(model: &SummaryModel, tokens: &Tokens) -> Div {
    let title = div()
        .flex()
        .flex_row()
        .flex_none()
        .items_start()
        .p(tokens.spacing)
        .pb(tokens.spacing_half)
        .text_size(tokens.font_size_md)
        .font_weight(FontWeight(f32::from(tokens.font_weight_semibold)))
        .line_height(layout::SUMMARY_TITLE_LINE_HEIGHT);
    match model {
        SummaryModel::Single(commit) => title
            .when(commit.is_summary_empty, |title| {
                title.text_color(tokens.text_secondary_color)
            })
            .child(div().min_w_0().child(commit.summary.clone())),
        SummaryModel::Range {
            in_diff,
            unreachable,
        } => {
            let count: AnyElement = match unreachable {
                Some(_) => LinkButton::new("commits-in-diff", in_diff.clone())
                    .availability(Availability::Disabled)
                    .into_any_element(),
                None => div().child(in_diff.clone()).into_any_element(),
            };
            title.child(
                div()
                    .flex()
                    .flex_row()
                    .flex_1()
                    .gap(tokens.spacing_half)
                    .child(SHOWING_CHANGES_FROM)
                    .child(count),
            )
        }
    }
}

fn description(body: &SharedString, expansion: Expansion, tokens: &Tokens) -> Option<Div> {
    if body.is_empty() {
        return None;
    }
    let scroll = div()
        .id("commit-description")
        .flex_1()
        .overflow_y_scroll()
        .when(expansion == Expansion::Collapsed, |scroll| {
            scroll
                .max_h(layout::DESCRIPTION_COLLAPSED_MAXIMUM_HEIGHT)
                .min_h(layout::DESCRIPTION_COLLAPSED_MINIMUM_HEIGHT)
        })
        .child(
            div()
                .p(tokens.spacing_half)
                .bg(tokens.box_alt_background_color)
                .font_family(typography::MONOSPACE_FAMILY)
                .text_size(tokens.font_size_sm)
                .child(body.clone()),
        );
    Some(
        div()
            .flex()
            .flex_none()
            .min_h(layout::DESCRIPTION_MINIMUM_HEIGHT)
            .pb(tokens.spacing_half)
            .child(scroll),
    )
}

fn unreachable_info(label: &SharedString, tokens: &Tokens) -> Div {
    div()
        .flex()
        .flex_row()
        .flex_none()
        .items_center()
        .px(tokens.spacing)
        .pb(tokens.spacing)
        .child(
            icon(octicons::INFO, layout::META_ICON_HEIGHT)
                .mr(tokens.spacing_half)
                .text_color(tokens.text_color),
        )
        .child(
            div().mr(tokens.spacing_half).child(
                LinkButton::new("unreachable-commits", label.clone())
                    .availability(Availability::Disabled),
            ),
        )
        .child(NOT_INCLUDED)
}

pub(super) fn commit_summary(
    model: &SummaryModel,
    expansion: Expansion,
    handlers: SummaryHandlers,
    tokens: &'static Tokens,
) -> impl IntoElement {
    let container = div()
        .id("expandable-commit-summary")
        .flex()
        .flex_col()
        .flex_initial()
        .min_h_0()
        .border_b(tokens.base_border.width)
        .border_color(tokens.base_border.color);
    match model {
        SummaryModel::Single(commit) => container
            .child(title(model, tokens).child(expander(expansion, handlers.on_toggle, tokens)))
            .child(
                div()
                    .id("beneath-summary")
                    .flex()
                    .flex_col()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px(tokens.spacing)
                    .pb(tokens.spacing_half)
                    .children(description(&commit.body, expansion, tokens))
                    .child(meta(commit, expansion, handlers.meta, tokens)),
            ),
        SummaryModel::Range { unreachable, .. } => container.child(title(model, tokens)).children(
            unreachable
                .as_ref()
                .map(|label| unreachable_info(label, tokens)),
        ),
    }
}
