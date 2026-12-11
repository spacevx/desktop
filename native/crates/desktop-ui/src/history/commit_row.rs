use std::time::SystemTime;

use desktop_kit::{
    ListHandle, RowContext, Theme, TooltipDirection, TooltipExt,
    icons::{icon, octicons},
    tokens::{Tokens, history as layout},
};
use desktop_state::{
    CommitAuthor, RepositoryState, SelectionGesture, attribution, avatar_users, relative_time,
    summary_text, unpushed_indicator_title,
};
use gpui_kit::{
    AnyElement, App, Div, Entity, FontWeight, InteractiveElement, IntoElement, MouseButton,
    MouseDownEvent, ParentElement, Rgba, SharedString, StatefulInteractiveElement, Styled, Window,
    div, relative,
};

use super::{avatar_stack::avatar_stack, commit_drag, commit_list, commit_menu};

const ROW_ID: &str = "commit";
const UNPUSHED_ID: &str = "unpushed-indicator";
const BYLINE_SEPARATOR: &str = " • ";

#[derive(Clone)]
pub(super) struct RowSource {
    pub(super) repository: Entity<RepositoryState>,
    pub(super) list: ListHandle,
    pub(super) has_remotes: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Emphasis {
    Resting,
    Selected,
    SelectedActive,
}

struct BadgeColors {
    text: Rgba,
    background: Rgba,
    row: Rgba,
}

impl Emphasis {
    const fn of(is_selected: bool, is_list_focused: bool) -> Self {
        match (is_selected, is_list_focused) {
            (false, _) => Self::Resting,
            (true, false) => Self::Selected,
            (true, true) => Self::SelectedActive,
        }
    }

    const fn badge(self, tokens: &Tokens) -> BadgeColors {
        match self {
            Self::Resting => BadgeColors {
                text: tokens.list_item_badge_color,
                background: tokens.list_item_badge_background_color,
                row: tokens.background_color,
            },
            Self::Selected => BadgeColors {
                text: tokens.list_item_selected_badge_color,
                background: tokens.list_item_selected_badge_background_color,
                row: tokens.box_selected_background_color,
            },
            Self::SelectedActive => BadgeColors {
                text: tokens.list_item_selected_active_badge_color,
                background: tokens.list_item_selected_active_badge_background_color,
                row: tokens.box_selected_active_background_color,
            },
        }
    }

    const fn text(self, tokens: &Tokens) -> Rgba {
        match self {
            Self::Resting => tokens.text_color,
            Self::Selected => tokens.box_selected_text_color,
            Self::SelectedActive => tokens.box_selected_active_text_color,
        }
    }
}

struct RowCommit {
    summary: SharedString,
    is_summary_empty: bool,
    authors: Vec<CommitAuthor>,
    byline: SharedString,
    tags: Vec<String>,
    unpushed_title: Option<String>,
    is_selected: bool,
}

impl RowCommit {
    fn read(source: &RowSource, repository: &RepositoryState, row: usize) -> Option<Self> {
        let history = repository.history();
        let commit = history.commit_at(row)?;
        let authors = avatar_users(commit);
        let time = relative_time(commit.author.date, SystemTime::now()).text;
        let is_local = history.is_local(&commit.sha);
        Some(Self {
            summary: summary_text(commit).to_owned().into(),
            is_summary_empty: commit.summary.is_empty(),
            byline: format!("{}{BYLINE_SEPARATOR}{time}", attribution(&authors)).into(),
            authors,
            tags: commit.tags.clone(),
            unpushed_title: unpushed_indicator_title(is_local, 0).filter(|_| source.has_remotes),
            is_selected: history.selection().shas().contains(&commit.sha),
        })
    }
}

fn tag_indicator(tags: &[String], colors: &BadgeColors, tokens: &Tokens) -> Option<Div> {
    let first = tags.first()?;
    let more = (tags.len() > 1).then(|| {
        div()
            .flex_none()
            .w(tokens.spacing)
            .ml(-layout::TAG_MORE_OVERLAP)
            .rounded_r(tokens.border_radius)
            .bg(colors.background)
    });
    Some(
        div()
            .flex()
            .flex_row()
            .flex_initial()
            .h_full()
            .min_w_0()
            .child(
                div()
                    .flex_auto()
                    .min_w_0()
                    .px(tokens.spacing_half)
                    .rounded(tokens.border_radius)
                    .bg(colors.background)
                    .truncate()
                    .child(SharedString::from(first.clone())),
            )
            .children(more),
    )
}

fn unpushed_indicator(
    row: usize,
    title: String,
    colors: &BadgeColors,
    tokens: &Tokens,
) -> impl IntoElement {
    div()
        .id((UNPUSHED_ID, row))
        .flex()
        .flex_none()
        .items_center()
        .h_full()
        .px(tokens.spacing_half)
        .ml(tokens.spacing_half)
        .rounded(layout::UNPUSHED_INDICATOR_RADIUS)
        .bg(colors.background)
        .child(icon(octicons::ARROW_UP, layout::INDICATOR_ICON_HEIGHT).text_color(colors.text))
        .with_tooltip(title, TooltipDirection::South)
}

fn indicators(row: usize, commit: &RowCommit, emphasis: Emphasis, tokens: &Tokens) -> Option<Div> {
    let colors = emphasis.badge(tokens);
    let tags = tag_indicator(&commit.tags, &colors, tokens);
    let unpushed = commit
        .unpushed_title
        .clone()
        .map(|title| unpushed_indicator(row, title, &colors, tokens));
    if tags.is_none() && unpushed.is_none() {
        return None;
    }
    Some(
        div()
            .flex()
            .flex_row()
            .flex_auto()
            .justify_end()
            .ml(tokens.spacing)
            .h(layout::INDICATOR_HEIGHT)
            .line_height(layout::INDICATOR_HEIGHT)
            .max_w(relative(layout::INDICATORS_MAXIMUM_FRACTION))
            .text_color(colors.text)
            .children(tags)
            .children(unpushed),
    )
}

fn info(commit: &RowCommit, emphasis: Emphasis, tokens: &Tokens) -> Div {
    let summary_color = if commit.is_summary_empty && emphasis == Emphasis::Resting {
        tokens.text_secondary_color
    } else {
        emphasis.text(tokens)
    };
    div()
        .flex()
        .flex_col()
        .flex_auto()
        .min_w(layout::COMMIT_INFO_MINIMUM_WIDTH)
        .overflow_hidden()
        .mt(layout::COMMIT_INFO_TOP_OFFSET)
        .child(
            div()
                .truncate()
                .font_weight(FontWeight(f32::from(tokens.font_weight_semibold)))
                .text_color(summary_color)
                .child(commit.summary.clone()),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .mt(layout::COMMIT_DESCRIPTION_TOP_MARGIN)
                .child(avatar_stack(&commit.authors))
                .child(div().min_w_0().truncate().child(commit.byline.clone())),
        )
}

fn modified_click(
    source: &RowSource,
    row: usize,
) -> impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static {
    let source = source.clone();
    move |event, window, cx| {
        let gesture = if event.modifiers.shift {
            SelectionGesture::Extend
        } else if event.modifiers.control {
            SelectionGesture::Toggle
        } else {
            if commit_drag::is_in_multiple_selection(&source.repository, row, cx) {
                source.list.focus(window, cx);
                cx.stop_propagation();
            }
            return;
        };
        source.list.focus(window, cx);
        commit_list::click_row(&source.repository, row, gesture, cx);
        cx.stop_propagation();
    }
}

fn menu_click(
    source: &RowSource,
    row: usize,
) -> impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static {
    let source = source.clone();
    move |_event, window, cx| {
        source.list.focus(window, cx);
        commit_menu::open(&source.repository, row, window, cx);
    }
}

pub(super) fn commit_row(
    source: &RowSource,
    context: RowContext,
    _window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let tokens = Theme::tokens(cx);
    let row = context.index;
    let Some(commit) = RowCommit::read(source, source.repository.read(cx), row) else {
        return div().into_any_element();
    };
    let emphasis = Emphasis::of(
        context.is_selected || commit.is_selected || commit_drag::is_keyboard_selected(row, cx),
        context.is_list_focused,
    );
    let indicator = commit_drag::row_indicator(row, cx);
    let element = div()
        .id((ROW_ID, row))
        .relative()
        .flex()
        .flex_row()
        .items_center()
        .size_full()
        .min_w_0()
        .pl(tokens.spacing)
        .pr(tokens.spacing + tokens.spacing_half)
        .border_b(tokens.base_border.width)
        .border_color(tokens.base_border.color)
        .bg(emphasis.badge(tokens).row)
        .text_color(emphasis.text(tokens))
        .on_mouse_down(MouseButton::Left, modified_click(source, row))
        .on_click(commit_drag::plain_click(&source.repository, row))
        .on_mouse_down(MouseButton::Right, menu_click(source, row))
        .child(info(&commit, emphasis, tokens))
        .children(indicators(row, &commit, emphasis, tokens))
        .children(indicator);
    commit_drag::draggable_row(element, &source.repository, row, cx).into_any_element()
}
