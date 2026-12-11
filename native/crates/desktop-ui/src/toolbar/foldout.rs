use desktop_kit::Theme;
use desktop_state::{AppState, Foldout};
use gpui_kit::{
    AnyElement, App, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent, MouseButton,
    ParentElement, Pixels, RenderOnce, Size, Styled, Window, deferred, div,
};

const CLOSE_KEY: &str = "escape";

fn close(foldout: Foldout, cx: &mut App) {
    AppState::global(cx).update(cx, |state, cx| state.close_foldout(foldout, cx));
}

pub(super) fn toggle(foldout: Foldout, cx: &mut App) {
    AppState::global(cx).update(cx, |state, cx| state.toggle_foldout(foldout, cx));
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct FoldoutPlacement {
    pub(crate) top: Pixels,
    pub(crate) left: Pixels,
    pub(crate) width: Pixels,
    pub(crate) container: Size<Pixels>,
}

#[derive(IntoElement)]
pub(crate) struct FoldoutLayer {
    foldout: Foldout,
    placement: FoldoutPlacement,
    focus: FocusHandle,
    content: AnyElement,
}

impl FoldoutLayer {
    pub(crate) fn new(
        foldout: Foldout,
        placement: FoldoutPlacement,
        focus: &FocusHandle,
        content: impl IntoElement,
    ) -> Self {
        Self {
            foldout,
            placement,
            focus: focus.clone(),
            content: content.into_any_element(),
        }
    }
}

impl RenderOnce for FoldoutLayer {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = Theme::tokens(cx);
        let foldout = self.foldout;
        let placement = self.placement;
        let overlay = div()
            .id("foldout-overlay")
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .bg(tokens.overlay_background_color)
            .on_mouse_down(MouseButton::Left, move |_event, _window, cx| {
                close(foldout, cx);
            });
        let panel = div()
            .id("foldout")
            .track_focus(&self.focus)
            .on_key_down(move |event: &KeyDownEvent, _window, cx| {
                if event.keystroke.key == CLOSE_KEY {
                    close(foldout, cx);
                    cx.stop_propagation();
                }
            })
            .occlude()
            .absolute()
            .top_0()
            .left(placement.left)
            .w(placement.width)
            .h_full()
            .flex()
            .flex_col()
            .bg(tokens.background_color)
            .text_color(tokens.text_color)
            .child(self.content);
        let container = div()
            .id("foldout-container")
            .occlude()
            .absolute()
            .top(placement.top)
            .left_0()
            .w(placement.container.width)
            .h(placement.container.height)
            .child(overlay)
            .child(panel);
        deferred(container).with_priority(usize::from(tokens.foldout_z_index))
    }
}
