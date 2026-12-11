use desktop_kit::{
    icons::{IconSymbol, icon, window as glyphs},
    tokens::window as chrome,
};
use gpui_kit::{
    App, Div, InteractiveElement, IntoElement, ParentElement, RenderOnce, Rgba, Stateful,
    StatefulInteractiveElement, Styled, Window, WindowControlArea, div,
};

const FULL_OPACITY: f32 = 1.0;

#[derive(IntoElement)]
pub(crate) struct WindowControls;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Control {
    Minimize,
    Maximize,
    Restore,
    Close,
}

impl Control {
    const fn name(self) -> &'static str {
        match self {
            Self::Minimize => "minimize",
            Self::Maximize => "maximize",
            Self::Restore => "restore",
            Self::Close => "close",
        }
    }

    const fn symbol(self) -> IconSymbol {
        match self {
            Self::Minimize => glyphs::MINIMIZE,
            Self::Maximize => glyphs::MAXIMIZE,
            Self::Restore => glyphs::RESTORE,
            Self::Close => glyphs::CLOSE,
        }
    }

    const fn area(self) -> WindowControlArea {
        match self {
            Self::Minimize => WindowControlArea::Min,
            Self::Maximize | Self::Restore => WindowControlArea::Max,
            Self::Close => WindowControlArea::Close,
        }
    }

    const fn hover_background(self) -> Rgba {
        match self {
            Self::Minimize | Self::Maximize | Self::Restore => {
                chrome::CONTROL_HOVER_BACKGROUND_COLOR
            }
            Self::Close => chrome::CLOSE_HOVER_BACKGROUND_COLOR,
        }
    }

    const fn active_background(self) -> Rgba {
        match self {
            Self::Minimize | Self::Maximize | Self::Restore => {
                chrome::CONTROL_ACTIVE_BACKGROUND_COLOR
            }
            Self::Close => chrome::CLOSE_ACTIVE_BACKGROUND_COLOR,
        }
    }

    fn button(self, resting_opacity: f32) -> Stateful<Div> {
        let glyph = icon(self.symbol(), chrome::CONTROL_GLYPH_HEIGHT)
            .text_color(chrome::CONTROL_COLOR)
            .group_hover(self.name(), |style| {
                style.text_color(chrome::CONTROL_HOVER_COLOR)
            });

        div()
            .id(self.name())
            .group(self.name())
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .w(chrome::CONTROL_WIDTH)
            .h_full()
            .opacity(resting_opacity)
            .window_control_area(self.area())
            .hover(|style| style.bg(self.hover_background()).opacity(FULL_OPACITY))
            .active(|style| style.bg(self.active_background()))
            .child(glyph)
    }
}

impl RenderOnce for WindowControls {
    fn render(self, window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let resting_opacity = if window.is_window_active() {
            FULL_OPACITY
        } else {
            chrome::INACTIVE_OPACITY
        };
        let maximize_or_restore = if window.is_maximized() {
            Control::Restore
        } else {
            Control::Maximize
        };
        let controls = [Control::Minimize, maximize_or_restore, Control::Close];

        div()
            .flex()
            .flex_row()
            .flex_none()
            .h_full()
            .children(controls.map(|control| control.button(resting_opacity)))
    }
}
