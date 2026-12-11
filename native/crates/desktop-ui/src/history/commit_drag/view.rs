use desktop_kit::{Theme, tokens::squash as metrics};
use desktop_state::{CommitDropTarget, DraggedCommits};
use gpui_kit::{
    Context, IntoElement, ParentElement, Pixels, Point, Render, Styled, Task, Window, div,
};

use super::{
    dragged_target,
    element::{DragElement, ElementMode, drag_element},
};

pub(super) struct CommitDragView {
    payload: DraggedCommits,
    cursor_offset: Point<Pixels>,
    shown_target: Option<CommitDropTarget>,
    is_tooltip_visible: bool,
    tooltip_timer: Option<Task<()>>,
}

impl CommitDragView {
    pub(super) const fn new(payload: DraggedCommits, cursor_offset: Point<Pixels>) -> Self {
        Self {
            payload,
            cursor_offset,
            shown_target: None,
            is_tooltip_visible: false,
            tooltip_timer: None,
        }
    }

    fn follow_target(&mut self, window: &Window, cx: &mut Context<'_, Self>) {
        let target = dragged_target(cx);
        if target == self.shown_target {
            return;
        }
        self.is_tooltip_visible = false;
        self.tooltip_timer = target.as_ref().map(|_| {
            cx.spawn_in(window, async move |this, cx| {
                cx.background_executor()
                    .timer(metrics::DRAG_TOOLTIP_DELAY)
                    .await;
                this.update_in(cx, |this, window, cx| {
                    this.is_tooltip_visible = true;
                    cx.notify();
                    window.refresh();
                })
                .ok();
            })
        });
        self.shown_target = target;
    }
}

impl Render for CommitDragView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        self.follow_target(window, cx);
        let tokens = Theme::tokens(cx);
        let content = self.payload.first().map(|commit| {
            drag_element(
                &DragElement {
                    commit,
                    count: self.payload.commits.len(),
                    mode: ElementMode::Mouse,
                    tooltip: self
                        .shown_target
                        .as_ref()
                        .filter(|_| self.is_tooltip_visible),
                },
                tokens,
            )
        });
        div()
            .pl(self.cursor_offset.x)
            .pt(self.cursor_offset.y + metrics::DRAG_ELEMENT_MOUSE_OFFSET)
            .children(content)
    }
}
