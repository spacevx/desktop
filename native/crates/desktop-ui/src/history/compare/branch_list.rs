use std::rc::Rc;

use desktop_kit::{
    List, RowContext, Theme,
    tokens::{branches as branch_metrics, compare as metrics},
};
use desktop_models::Branch;
use desktop_state::RepositoryState;
use gpui_kit::{
    AnyElement, App, Context, Entity, InteractiveElement, IntoElement, ParentElement, SharedString,
    Styled, div,
};

use super::{
    CompareView,
    branch_row::{BranchRowModel, branch_row, group_header},
    rows::{BranchRow, BranchRows},
};

const LIST_LABEL: &str = "Branches";
const NO_BRANCHES_FOUND: &str = "Sorry, I can't find that branch";

fn request_counts(repository: &Entity<RepositoryState>, branch: &Branch, cx: &mut App) {
    let repository = repository.clone();
    let branch = branch.clone();
    cx.defer(move |cx| {
        repository.update(cx, |repository, cx| {
            repository.request_branch_ahead_behind(&branch, cx);
        });
    });
}

fn render_row(
    rows: &BranchRows,
    repository: &Entity<RepositoryState>,
    context: RowContext,
    cx: &mut App,
) -> AnyElement {
    let tokens = Theme::tokens(cx);
    match rows.get(context.index) {
        Some(BranchRow::Header(kind)) => group_header(*kind, tokens),
        Some(BranchRow::Item { branch, filtered }) => {
            let state = repository.read(cx);
            let ahead_behind = state.branch_ahead_behind(branch);
            let model = BranchRowModel {
                branch,
                filtered,
                current: state.tip().branch(),
                ahead_behind,
            };
            let row = branch_row(&model, context, tokens);
            if ahead_behind.is_none() {
                request_counts(repository, branch, cx);
            }
            row
        }
        None => div().into_any_element(),
    }
}

fn row_label(rows: &BranchRows, row: usize) -> SharedString {
    match rows.get(row) {
        Some(BranchRow::Header(kind)) => SharedString::new_static(kind.label()),
        Some(BranchRow::Item { filtered, .. }) => filtered.item.text.clone(),
        None => SharedString::default(),
    }
}

impl CompareView {
    fn no_branches(cx: &App) -> AnyElement {
        let tokens = Theme::tokens(cx);
        div()
            .flex()
            .flex_col()
            .flex_1()
            .items_center()
            .w(branch_metrics::NO_BRANCHES_WIDTH)
            .mt(tokens.spacing_double)
            .p(tokens.spacing)
            .text_center()
            .text_color(tokens.text_secondary_color)
            .child(NO_BRANCHES_FOUND)
            .into_any_element()
    }

    pub(super) fn branch_list(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        if !self.rows.has_items() {
            return Self::no_branches(cx);
        }
        let rows = Rc::clone(&self.rows);
        let labels = Rc::clone(&self.rows);
        let selectable = Rc::clone(&self.rows);
        let repository = self.repository.clone();
        let select = cx.weak_entity();
        let activate = select.clone();
        let click = select.clone();
        let list = List::new(
            "compare-branch-list",
            &self.list,
            metrics::BRANCH_ROW_HEIGHT,
            move |context, _window, cx| render_row(&rows, &repository, context, cx),
        )
        .row_count(self.rows.len())
        .selected_row(self.selected_row)
        .accessibility_label(LIST_LABEL)
        .row_label(move |row| row_label(&labels, row))
        .can_select_row(move |row| selectable.is_item(row))
        .on_selected_row_changed(move |row, _window, cx| {
            select.update(cx, |this, cx| this.select_row(row, cx)).ok();
        })
        .on_row_activated(move |row, _window, cx| {
            activate
                .update(cx, |this, cx| this.compare_row(row, cx))
                .ok();
        })
        .on_row_clicked(move |row, _window, cx| {
            click.update(cx, |this, cx| this.compare_row(row, cx)).ok();
        });
        div()
            .id("compare-branch-list-container")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .capture_key_down(cx.listener(Self::on_list_key))
            .child(list)
            .into_any_element()
    }
}
