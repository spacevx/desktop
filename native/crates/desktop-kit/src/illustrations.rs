use std::{
    future::Future,
    hash::{Hash, Hasher},
    sync::Arc,
};

use gpui_kit::{App, Asset, ImageCacheError, Img, Pixels, RenderImage, Styled, Window, img, px};

const RASTER_SCALE: f32 = 3.0;

#[derive(Clone, Copy, Debug)]
pub struct Illustration {
    name: &'static str,
    width: f32,
    height: f32,
    document: &'static [u8],
}

impl PartialEq for Illustration {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
    }
}

impl Eq for Illustration {}

impl Hash for Illustration {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.name.hash(state);
    }
}

impl Illustration {
    const fn new(name: &'static str, width: f32, height: f32, document: &'static [u8]) -> Self {
        Self {
            name,
            width,
            height,
            document,
        }
    }

    pub fn width(self) -> Pixels {
        px(self.width)
    }

    pub fn height(self) -> Pixels {
        px(self.height)
    }

    pub fn height_for_width(self, width: Pixels) -> Pixels {
        width * (self.height / self.width)
    }

    pub fn width_for_height(self, height: Pixels) -> Pixels {
        height * (self.width / self.height)
    }
}

pub const EMPTY_NO_COMMIT: Illustration = Illustration::new(
    "empty-no-commit",
    288.0,
    138.0,
    include_bytes!("../assets/illustrations/empty-no-commit.svg"),
);

pub const EMPTY_NO_BRANCHES: Illustration = Illustration::new(
    "empty-no-branches",
    257.0,
    85.0,
    include_bytes!("../assets/illustrations/empty-no-branches.svg"),
);

pub const EMPTY_NO_FILE_SELECTED: Illustration = Illustration::new(
    "empty-no-file-selected",
    288.0,
    147.0,
    include_bytes!("../assets/illustrations/empty-no-file-selected.svg"),
);

pub const MULTIPLE_FILES_SELECTED: Illustration = Illustration::new(
    "multiple-files-selected",
    379.0,
    177.0,
    include_bytes!("../assets/illustrations/multiple-files-selected.svg"),
);

pub const PAPER_STACK: Illustration = Illustration::new(
    "paper-stack",
    70.0,
    73.0,
    include_bytes!("../assets/illustrations/paper-stack.svg"),
);

pub const UFO_ALERT: Illustration = Illustration::new(
    "ufo-alert",
    56.0,
    61.0,
    include_bytes!("../assets/illustrations/ufo-alert.svg"),
);

pub const WELCOME_LEFT_TOP: Illustration = Illustration::new(
    "welcome-illustration-left-top",
    42.2971,
    43.835_956,
    include_bytes!("../assets/illustrations/welcome-illustration-left-top.svg"),
);

pub const WELCOME_LEFT_BOTTOM: Illustration = Illustration::new(
    "welcome-illustration-left-bottom",
    113.997_02,
    172.302_63,
    include_bytes!("../assets/illustrations/welcome-illustration-left-bottom.svg"),
);

pub const THEME_LIGHT: Illustration = Illustration::new(
    "ghd-light",
    228.0,
    120.0,
    include_bytes!("../assets/illustrations/ghd-light.svg"),
);

pub const THEME_DARK: Illustration = Illustration::new(
    "ghd-dark",
    228.0,
    120.0,
    include_bytes!("../assets/illustrations/ghd-dark.svg"),
);

enum IllustrationLoader {}

impl Asset for IllustrationLoader {
    type Source = Illustration;
    type Output = Result<Arc<RenderImage>, ImageCacheError>;

    fn load(
        source: Self::Source,
        cx: &mut App,
    ) -> impl Future<Output = Self::Output> + Send + 'static {
        let renderer = cx.svg_renderer();
        async move {
            renderer
                .render_single_frame(source.document, RASTER_SCALE)
                .map_err(Into::into)
        }
    }
}

pub fn illustration(illustration: Illustration) -> Img {
    img(move |window: &mut Window, cx: &mut App| {
        window.use_asset::<IllustrationLoader>(&illustration, cx)
    })
    .w(illustration.width())
    .h(illustration.height())
    .flex_none()
}

#[cfg(test)]
mod tests {
    use gpui_kit::px;

    use super::{
        EMPTY_NO_BRANCHES, EMPTY_NO_COMMIT, EMPTY_NO_FILE_SELECTED, MULTIPLE_FILES_SELECTED,
        PAPER_STACK, THEME_DARK, THEME_LIGHT, UFO_ALERT, WELCOME_LEFT_BOTTOM, WELCOME_LEFT_TOP,
    };

    #[test]
    fn embeds_every_illustration_as_a_vector_document() {
        for illustration in [
            EMPTY_NO_BRANCHES,
            EMPTY_NO_COMMIT,
            EMPTY_NO_FILE_SELECTED,
            MULTIPLE_FILES_SELECTED,
            PAPER_STACK,
            THEME_DARK,
            THEME_LIGHT,
            UFO_ALERT,
            WELCOME_LEFT_TOP,
            WELCOME_LEFT_BOTTOM,
        ] {
            let document = std::str::from_utf8(illustration.document).unwrap();
            assert!(document.contains("<svg"));
        }
    }

    #[test]
    fn keeps_the_aspect_ratio_when_resized() {
        assert_eq!(PAPER_STACK.height_for_width(px(140.0)), px(146.0));
        assert_eq!(PAPER_STACK.width_for_height(px(146.0)), px(140.0));
    }
}
