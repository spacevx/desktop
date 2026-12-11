mod bytes;
mod difference;
mod settings;
mod sizing;
mod source;
#[cfg(test)]
mod test_images;

use desktop_models::{AppFileStatusKind, ImageDiff};

pub use self::{
    bytes::{SizeChange, SizeChangeKind, byte_count, format_bytes, size_change},
    difference::{MAXIMUM_BLEND_SIDE, difference_image},
    settings::{IMAGE_DIFF_TYPES, ImageDiffSettings, image_diff_type_at, image_diff_type_index},
    sizing::{ImageSize, aspect_fit_size, max_fit_size},
    source::DiffImage,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ImageDiffLayout {
    Modified {
        previous: DiffImage,
        current: DiffImage,
    },
    Added(DiffImage),
    Deleted(DiffImage),
    Nothing,
}

const fn is_new(kind: AppFileStatusKind) -> bool {
    matches!(kind, AppFileStatusKind::New | AppFileStatusKind::Untracked)
}

impl ImageDiffLayout {
    pub fn prepare(diff: &ImageDiff, kind: AppFileStatusKind) -> Self {
        match (&diff.previous, &diff.current) {
            (Some(previous), Some(current)) => Self::Modified {
                previous: DiffImage::prepare(previous),
                current: DiffImage::prepare(current),
            },
            (_, Some(current)) if is_new(kind) => Self::Added(DiffImage::prepare(current)),
            (Some(previous), _) if kind == AppFileStatusKind::Deleted => {
                Self::Deleted(DiffImage::prepare(previous))
            }
            _ => Self::Nothing,
        }
    }
}

#[cfg(test)]
mod tests {
    use desktop_models::{AppFileStatusKind, Image, ImageDiff};

    use super::{ImageDiffLayout, test_images::png};

    fn image() -> Option<Image> {
        [Image::new(png(2, 3), "image/png")].into_iter().next()
    }

    fn layout(previous: Option<Image>, current: Option<Image>, kind: AppFileStatusKind) -> String {
        match ImageDiffLayout::prepare(&ImageDiff { previous, current }, kind) {
            ImageDiffLayout::Modified { .. } => "modified",
            ImageDiffLayout::Added(_) => "added",
            ImageDiffLayout::Deleted(_) => "deleted",
            ImageDiffLayout::Nothing => "nothing",
        }
        .to_owned()
    }

    #[test]
    fn picks_the_layout_desktop_renders() {
        let modified = AppFileStatusKind::Modified;
        assert_eq!(layout(image(), image(), modified), "modified");
        assert_eq!(layout(None, image(), AppFileStatusKind::Untracked), "added");
        assert_eq!(layout(None, image(), AppFileStatusKind::New), "added");
        assert_eq!(layout(image(), None, AppFileStatusKind::Deleted), "deleted");
        assert_eq!(layout(None, image(), modified), "nothing");
        assert_eq!(layout(image(), None, modified), "nothing");
        assert_eq!(layout(None, None, AppFileStatusKind::Conflicted), "nothing");
    }
}
