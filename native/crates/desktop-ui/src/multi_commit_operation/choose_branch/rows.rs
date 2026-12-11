use std::{cell::RefCell, collections::HashMap, rc::Rc};

use desktop_kit::{
    FilterListGroup, FilterListItem, FilteredItem, RowContext, highlighted_text,
    icons::{icon, octicons},
    tokens::{Tokens, toolbar as metrics},
};
use desktop_models::{Branch, BranchKind};
use desktop_state::BranchGroup;
use gpui_kit::{AnyElement, IntoElement, ParentElement, Rgba, SharedString, Styled, div};

#[derive(Default)]
pub(super) struct BranchRows {
    pub(super) branches: HashMap<SharedString, Branch>,
    pub(super) current: Option<Branch>,
}

pub(super) type SharedRows = Rc<RefCell<BranchRows>>;

pub(super) fn branch_id(branch: &Branch) -> SharedString {
    SharedString::from(branch.reference.clone())
}

fn is_current(branch: &Branch, current: Option<&Branch>) -> bool {
    branch.kind == BranchKind::Local && current.is_some_and(|current| current.name == branch.name)
}

const fn text_color(context: RowContext, tokens: &Tokens) -> Rgba {
    match (context.is_selected, context.is_list_focused) {
        (true, true) => tokens.box_selected_active_text_color,
        (true, false) => tokens.box_selected_text_color,
        (false, _) => tokens.text_color,
    }
}

pub(super) fn row(
    rows: &BranchRows,
    filtered: &FilteredItem,
    context: RowContext,
    tokens: &Tokens,
) -> AnyElement {
    let Some(branch) = rows.branches.get(&filtered.item.id) else {
        return div().into_any_element();
    };
    let symbol = if is_current(branch, rows.current.as_ref()) {
        octicons::CHECK
    } else {
        octicons::GIT_BRANCH
    };
    let color = text_color(context, tokens);
    div()
        .flex()
        .flex_row()
        .items_center()
        .size_full()
        .min_w_0()
        .px(tokens.spacing)
        .child(
            div()
                .flex()
                .flex_none()
                .w(metrics::LIST_ICON_WIDTH)
                .mr(tokens.spacing_half)
                .child(icon(symbol, metrics::ICON_HEIGHT).text_color(color)),
        )
        .child(
            div()
                .min_w_0()
                .truncate()
                .text_color(color)
                .child(highlighted_text(filtered)),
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
