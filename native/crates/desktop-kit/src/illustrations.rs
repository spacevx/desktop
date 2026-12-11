use gpui_kit::{Img, Pixels, SharedString, Styled, img, px};

#[derive(Clone, Copy, Debug)]
pub struct Illustration {
    asset_path: &'static str,
    width: u16,
    height: u16,
    document: &'static [u8],
}

impl Illustration {
    const fn new(
        asset_path: &'static str,
        width: u16,
        height: u16,
        document: &'static [u8],
    ) -> Self {
        Self {
            asset_path,
            width,
            height,
            document,
        }
    }

    pub fn width(self) -> Pixels {
        px(f32::from(self.width))
    }

    pub fn height(self) -> Pixels {
        px(f32::from(self.height))
    }

    pub fn height_for_width(self, width: Pixels) -> Pixels {
        width * (f32::from(self.height) / f32::from(self.width))
    }

    pub fn width_for_height(self, height: Pixels) -> Pixels {
        height * (f32::from(self.width) / f32::from(self.height))
    }
}

pub const MULTIPLE_FILES_SELECTED: Illustration = Illustration::new(
    "illustrations/multiple-files-selected.svg",
    379,
    177,
    include_bytes!("../assets/illustrations/multiple-files-selected.svg"),
);

pub const PAPER_STACK: Illustration = Illustration::new(
    "illustrations/paper-stack.svg",
    70,
    73,
    include_bytes!("../assets/illustrations/paper-stack.svg"),
);

pub const UFO_ALERT: Illustration = Illustration::new(
    "illustrations/ufo-alert.svg",
    56,
    61,
    include_bytes!("../assets/illustrations/ufo-alert.svg"),
);

const ALL: &[Illustration] = &[MULTIPLE_FILES_SELECTED, PAPER_STACK, UFO_ALERT];

pub fn illustration(illustration: Illustration) -> Img {
    img(SharedString::new_static(illustration.asset_path))
        .w(illustration.width())
        .h(illustration.height())
        .flex_none()
}

pub(crate) fn document(asset_path: &str) -> Option<&'static [u8]> {
    ALL.iter()
        .find(|illustration| illustration.asset_path == asset_path)
        .map(|illustration| illustration.document)
}

#[cfg(test)]
mod tests {
    use gpui_kit::px;

    use super::{ALL, PAPER_STACK, document};

    #[test]
    fn every_illustration_resolves_to_a_vector_document() {
        for illustration in ALL {
            let bytes = document(illustration.asset_path).unwrap();
            assert!(std::str::from_utf8(bytes).unwrap().contains("<svg"));
        }
        assert_eq!(document("illustrations/unknown.svg"), None);
    }

    #[test]
    fn keeps_the_aspect_ratio_when_resized() {
        assert_eq!(PAPER_STACK.height_for_width(px(140.0)), px(146.0));
        assert_eq!(PAPER_STACK.width_for_height(px(146.0)), px(140.0));
    }
}
