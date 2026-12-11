use std::sync::Arc;

use gpui_kit::{
    App, Image, ImageSource, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Window,
    base::{self, AvatarFallback, AvatarImage},
    px,
};

use crate::{
    Theme,
    icons::{custom, icon},
    tokens::layout,
};

#[derive(IntoElement)]
pub struct Avatar {
    size: u16,
    source: Option<ImageSource>,
}

impl Avatar {
    pub const fn new() -> Self {
        Self {
            size: layout::DEFAULT_AVATAR_SIZE,
            source: None,
        }
    }

    #[must_use]
    pub const fn size(mut self, size: u16) -> Self {
        self.size = size;
        self
    }

    #[must_use]
    pub fn source(mut self, source: impl Into<SharedString>) -> Self {
        self.source = Some(ImageSource::from(source.into()));
        self
    }

    #[must_use]
    pub fn image(mut self, image: Arc<Image>) -> Self {
        self.source = Some(ImageSource::from(image));
        self
    }
}

impl Default for Avatar {
    fn default() -> Self {
        Self::new()
    }
}

impl RenderOnce for Avatar {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = Theme::tokens(cx);
        let size = self.size;
        let fallback =
            move || icon(custom::DEFAULT_AVATAR, size).text_color(tokens.text_secondary_color);
        let avatar = base::Avatar::new()
            .flex()
            .flex_none()
            .size(px(f32::from(size)))
            .rounded_full()
            .overflow_hidden()
            .bg(tokens.box_alt_background_color);
        match self.source {
            Some(source) => avatar.image(AvatarImage::new(source).size_full().rounded_full()),
            None => avatar.fallback(AvatarFallback::new().child(fallback())),
        }
    }
}
