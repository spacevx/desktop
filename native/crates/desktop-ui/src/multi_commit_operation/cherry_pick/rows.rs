use std::{cell::RefCell, collections::HashMap, rc::Rc, time::SystemTime};

use desktop_kit::{
    FilterListGroup, FilterListItem, FilteredItem, RowContext, highlighted_text,
    icons::{icon, octicons},
    illustrations::{EMPTY_NO_BRANCHES, illustration},
    tokens::{Tokens, branches, toolbar as metrics},
};
use desktop_models::{Branch, BranchKind};
use desktop_state::{BranchGroup, BranchTipDates, relative_time};
use gpui_kit::{
    AnyElement, FontWeight, IntoElement, ParentElement, SharedString, Styled, div, relative,
};

use crate::toolbar::RowColors;

const NO_BRANCHES_TITLE: &str = "Sorry, I can't find that branch";
const NO_BRANCHES_SUBTITLE: &str = "Do you want to create a new branch instead?";

#[derive(Default)]
pub(super) struct RowData {
    pub(super) branches: HashMap<SharedString, Branch>,
    pub(super) current: Option<Branch>,
    pub(super) dates: BranchTipDates,
}

pub(super) type SharedRows = Rc<RefCell<RowData>>;

pub(super) fn branch_id(branch: &Branch) -> SharedString {
    SharedString::from(branch.reference.clone())
}

fn is_current(branch: &Branch, current: Option<&Branch>) -> bool {
    branch.kind == BranchKind::Local && current.is_some_and(|current| current.name == branch.name)
}

pub(super) fn row(
    rows: &RowData,
    filtered: &FilteredItem,
    context: RowContext,
    tokens: &Tokens,
) -> AnyElement {
    let Some(branch) = rows.branches.get(&filtered.item.id) else {
        return div().into_any_element();
    };
    let RowColors { text, secondary } = RowColors::of(context, tokens);
    let symbol = if is_current(branch, rows.current.as_ref()) {
        octicons::CHECK
    } else {
        octicons::GIT_BRANCH
    };
    let last_commit = rows
        .dates
        .get(&branch.tip)
        .map(|date| relative_time(*date, SystemTime::now()).text);
    div()
        .flex()
        .flex_row()
        .items_center()
        .size_full()
        .min_w_0()
        .px(tokens.spacing_double)
        .child(
            div()
                .flex()
                .flex_none()
                .w(metrics::LIST_ICON_WIDTH)
                .mr(tokens.spacing_half)
                .child(icon(symbol, metrics::ICON_HEIGHT).text_color(text)),
        )
        .child(
            div()
                .min_w_0()
                .max_w(relative(metrics::BRANCH_NAME_MAXIMUM_WIDTH))
                .mr(tokens.spacing_half)
                .truncate()
                .text_color(text)
                .child(highlighted_text(filtered)),
        )
        .child(
            div()
                .flex_1()
                .text_right()
                .whitespace_nowrap()
                .text_size(tokens.font_size_sm)
                .text_color(secondary)
                .children(last_commit),
        )
        .into_any_element()
}

pub(super) fn filter_groups(groups: &[BranchGroup]) -> Vec<FilterListGroup> {
    groups
        .iter()
        .filter(|group| !group.branches.is_empty())
        .map(|group| FilterListGroup {
            header: Some(SharedString::new_static(group.kind.label())),
            items: group
                .branches
                .iter()
                .map(|branch| FilterListItem {
                    id: branch_id(branch),
                    text: SharedString::from(branch.name.as_str().to_owned()),
                })
                .collect(),
        })
        .collect()
}

pub(super) fn no_branches(tokens: &Tokens) -> AnyElement {
    let image_width = branches::NO_BRANCHES_WIDTH - tokens.spacing * 2.0;
    div()
        .flex()
        .flex_col()
        .flex_none()
        .items_center()
        .w(branches::NO_BRANCHES_WIDTH)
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
                .child(NO_BRANCHES_TITLE),
        )
        .child(
            div()
                .mx(tokens.spacing_double)
                .text_size(tokens.font_size_sm)
                .child(NO_BRANCHES_SUBTITLE),
        )
        .into_any_element()
}
