use std::{io::Cursor, sync::Arc};

use desktop_models::Image;
use gpui_kit::{Image as RenderableImage, ImageFormat};
use image::{ImageDecoder, ImageReader, metadata::Orientation};

use super::ImageSize;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiffImage {
    pub source: Option<Arc<RenderableImage>>,
    pub pixel_size: Option<(u32, u32)>,
    pub bytes: usize,
}

pub(super) fn renderable_format(media_type: &str) -> Option<ImageFormat> {
    match media_type {
        "image/png" => Some(ImageFormat::Png),
        "image/jpg" => Some(ImageFormat::Jpeg),
        "image/gif" => Some(ImageFormat::Gif),
        "image/x-icon" => Some(ImageFormat::Ico),
        "image/webp" => Some(ImageFormat::Webp),
        "image/bmp" => Some(ImageFormat::Bmp),
        _ => None,
    }
}

pub(super) fn decoder_format(format: ImageFormat) -> Option<image::ImageFormat> {
    match format {
        ImageFormat::Png => Some(image::ImageFormat::Png),
        ImageFormat::Jpeg => Some(image::ImageFormat::Jpeg),
        ImageFormat::Gif => Some(image::ImageFormat::Gif),
        ImageFormat::Ico => Some(image::ImageFormat::Ico),
        ImageFormat::Webp => Some(image::ImageFormat::WebP),
        ImageFormat::Bmp => Some(image::ImageFormat::Bmp),
        ImageFormat::Svg | ImageFormat::Tiff | ImageFormat::Pnm => None,
    }
}

const fn is_rotated(orientation: Orientation) -> bool {
    match orientation {
        Orientation::Rotate90
        | Orientation::Rotate270
        | Orientation::Rotate90FlipH
        | Orientation::Rotate270FlipH => true,
        Orientation::NoTransforms
        | Orientation::Rotate180
        | Orientation::FlipHorizontal
        | Orientation::FlipVertical => false,
    }
}

fn pixel_size(bytes: &[u8], format: ImageFormat) -> Option<(u32, u32)> {
    let format = decoder_format(format)?;
    let mut decoder = ImageReader::with_format(Cursor::new(bytes), format)
        .into_decoder()
        .ok()?;
    let (width, height) = decoder.dimensions();
    let orientation = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    let size = if is_rotated(orientation) {
        (height, width)
    } else {
        (width, height)
    };
    (size.0 > 0 && size.1 > 0).then_some(size)
}

fn logical(pixels: u32) -> f32 {
    u16::try_from(pixels).map_or_else(|_| f32::from(u16::MAX), f32::from)
}

impl DiffImage {
    pub fn prepare(image: &Image) -> Self {
        let decodable = renderable_format(image.media_type)
            .and_then(|format| pixel_size(&image.contents, format).map(|size| (format, size)));
        let (source, pixel_size) = match decodable {
            Some((format, size)) => (
                Some(Arc::new(RenderableImage::from_bytes(
                    format,
                    image.contents.clone(),
                ))),
                Some(size),
            ),
            None => (None, None),
        };
        Self {
            source,
            pixel_size,
            bytes: image.bytes(),
        }
    }

    pub fn size(&self) -> ImageSize {
        self.pixel_size.map_or(ImageSize::ZERO, |(width, height)| {
            ImageSize::new(logical(width), logical(height))
        })
    }

    pub fn dimensions(&self) -> (u32, u32) {
        self.pixel_size.unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use desktop_models::Image;

    use super::{DiffImage, ImageSize};
    use crate::image_diff::test_images::png;

    #[test]
    fn reads_the_size_of_a_renderable_image() {
        let image = DiffImage::prepare(&Image::new(png(12, 7), "image/png"));
        assert!(image.source.is_some());
        assert_eq!(image.dimensions(), (12, 7));
        assert_eq!(image.size(), ImageSize::new(12.0, 7.0));
    }

    #[test]
    fn has_no_source_for_formats_that_cannot_be_decoded() {
        for media_type in ["image/avif", "image/vnd-ms.dds", "text/plain"] {
            let image = DiffImage::prepare(&Image::new(png(4, 4), media_type));
            assert!(image.source.is_none(), "{media_type}");
            assert_eq!(image.size(), ImageSize::ZERO);
        }
        let broken = DiffImage::prepare(&Image::new(vec![0x89, b'P', b'N', b'G'], "image/png"));
        assert!(broken.source.is_none());
        assert_eq!(broken.bytes, 4);
    }
}
