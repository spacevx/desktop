use desktop_kit::{
    DraggableExt, DropTargetExt, FilterListGroup, FilterListItem, InsertionEdge, List, Resizable,
    RowContext, Theme, insertion_indicator,
};
use gpui_kit::{
    Context, InteractiveElement, IntoElement, ParentElement, SharedString, Styled, div, px,
};

use crate::{
    Gallery,
    section::{row, section},
};

const ROW_COUNT: usize = 10_000;
pub(crate) const ROW_HEIGHT: f32 = 29.0;
const LIST_WIDTH: f32 = 250.0;
const LIST_HEIGHT: f32 = 180.0;
const MINIMUM_PANEL_WIDTH: f32 = 150.0;
const MAXIMUM_PANEL_WIDTH: f32 = 400.0;
const PANEL_HEIGHT: f32 = 60.0;
const DROP_ZONE_WIDTH: f32 = 220.0;

#[derive(Clone)]
struct DraggedCommit {
    summary: SharedString,
}

pub(crate) fn branch_groups() -> Vec<FilterListGroup> {
    let item = |name: &'static str| FilterListItem {
        id: SharedString::new_static(name),
        text: SharedString::new_static(name),
    };
    vec![
        FilterListGroup {
            header: Some(SharedString::new_static("Default branch")),
            items: vec![item("development")],
        },
        FilterListGroup {
            header: Some(SharedString::new_static("Recent branches")),
            items: vec![item("native-design-system"), item("fix-title-bar")],
        },
        FilterListGroup {
            header: Some(SharedString::new_static("Other branches")),
            items: vec![
                item("dark-theme-tokens"),
                item("feature/virtual-list"),
                item("releases/3.5.0"),
            ],
        },
    ]
}

fn framed(cx: &Context<'_, Gallery>) -> gpui_kit::Div {
    let tokens = Theme::tokens(cx);
    div()
        .flex()
        .flex_col()
        .w(px(LIST_WIDTH))
        .h(px(LIST_HEIGHT))
        .border_1()
        .border_color(tokens.box_border_color)
}

pub(crate) fn lists(gallery: &Gallery, cx: &Context<'_, Gallery>) -> impl IntoElement {
    let tokens = Theme::tokens(cx);
    let handle = cx.entity().downgrade();
    let list = List::new(
        "commits",
        &gallery.list,
        px(ROW_HEIGHT),
        move |context: RowContext, _window, _cx| {
            div()
                .px(tokens.spacing)
                .child(format!("Commit {}", context.index + 1))
                .into_any_element()
        },
    )
    .row_count(ROW_COUNT)
    .selected_row(gallery.list_selection)
    .accessibility_label("Commits")
    .row_label(|index| SharedString::from(format!("Commit {}", index + 1)))
    .on_selected_row_changed(move |selected, _window, cx| {
        handle
            .update(cx, |gallery, cx| {
                gallery.list_selection = Some(selected);
                cx.notify();
            })
            .ok();
    });

    section("Lists", cx).child(
        row(cx)
            .items_start()
            .gap(tokens.spacing_double)
            .child(framed(cx).child(list))
            .child(framed(cx).child(gallery.branches.clone())),
    )
}

fn resizable_panel(gallery: &Gallery, cx: &Context<'_, Gallery>) -> Resizable {
    let tokens = Theme::tokens(cx);
    let resize = cx.entity().downgrade();
    let reset = resize.clone();
    Resizable::new("sidebar", gallery.panel_width)
        .minimum_width(px(MINIMUM_PANEL_WIDTH))
        .maximum_width(px(MAXIMUM_PANEL_WIDTH))
        .on_resize(move |width, _window, cx| {
            resize
                .update(cx, |gallery, cx| {
                    gallery.panel_width = width;
                    cx.notify();
                })
                .ok();
        })
        .on_reset(move |_window, cx| {
            reset
                .update(cx, |gallery, cx| {
                    gallery.panel_width = px(LIST_WIDTH);
                    cx.notify();
                })
                .ok();
        })
        .child(
            div()
                .flex()
                .items_center()
                .h(px(PANEL_HEIGHT))
                .px(tokens.spacing)
                .bg(tokens.box_alt_background_color)
                .border_r_1()
                .border_color(tokens.box_border_color)
                .child(format!("Resizable panel: {}", gallery.panel_width)),
        )
}

fn drag_source(cx: &Context<'_, Gallery>) -> impl IntoElement {
    let tokens = Theme::tokens(cx);
    let commit = DraggedCommit {
        summary: SharedString::new_static("Fix crash on launch"),
    };
    div()
        .id("drag-source")
        .relative()
        .flex()
        .items_center()
        .h(px(ROW_HEIGHT))
        .px(tokens.spacing)
        .border_1()
        .border_color(tokens.box_border_color)
        .child(commit.summary.clone())
        .child(insertion_indicator(InsertionEdge::Bottom, tokens))
        .draggable(commit.clone(), commit.summary)
}

fn drop_zone(gallery: &Gallery, cx: &Context<'_, Gallery>) -> impl IntoElement {
    let tokens = Theme::tokens(cx);
    let handle = cx.entity().downgrade();
    div()
        .id("drop-target")
        .flex()
        .items_center()
        .w(px(DROP_ZONE_WIDTH))
        .h(px(PANEL_HEIGHT))
        .px(tokens.spacing)
        .border_1()
        .border_color(tokens.box_border_color)
        .drop_target(move |commit: &DraggedCommit, _window, cx| {
            let summary = commit.summary.clone();
            handle
                .update(cx, |gallery, cx| {
                    gallery.dropped = Some(summary);
                    cx.notify();
                })
                .ok();
        })
        .child(gallery.dropped.clone().map_or_else(
            || SharedString::new_static("Drop a commit here"),
            |summary| SharedString::from(format!("Dropped: {summary}")),
        ))
}

pub(crate) fn panels(gallery: &Gallery, cx: &Context<'_, Gallery>) -> impl IntoElement {
    let tokens = Theme::tokens(cx);
    section("Resizable panel and drag and drop", cx).child(
        row(cx)
            .items_start()
            .gap(tokens.spacing_double)
            .child(resizable_panel(gallery, cx))
            .child(drag_source(cx))
            .child(drop_zone(gallery, cx)),
    )
}
