use std::{io::Cursor, sync::Arc};

use gpui_kit::{Image as RenderableImage, RenderImage};
use image::{
    DynamicImage, Frame, ImageReader, RgbaImage,
    imageops::{self, FilterType},
};

use super::source::decoder_format;

pub const MAXIMUM_BLEND_SIDE: u32 = 4096;

const CHANNEL_MAXIMUM: u32 = 255;
const ALPHA_CHANNEL: usize = 3;
const COLOR_CHANNELS: usize = 3;

fn decode(image: &RenderableImage) -> Option<RgbaImage> {
    let format = decoder_format(image.format())?;
    let mut decoder = ImageReader::with_format(Cursor::new(image.bytes()), format)
        .into_decoder()
        .ok()?;
    let orientation = image::ImageDecoder::orientation(&mut decoder).ok();
    let mut pixels = DynamicImage::from_decoder(decoder).ok()?;
    if let Some(orientation) = orientation {
        pixels.apply_orientation(orientation);
    }
    Some(pixels.into_rgba8())
}

fn scaled_side(side: u32, longest: u32) -> u32 {
    let scaled = u64::from(side) * u64::from(MAXIMUM_BLEND_SIDE) / u64::from(longest.max(1));
    u32::try_from(scaled).unwrap_or(MAXIMUM_BLEND_SIDE).max(1)
}

fn limited(image: RgbaImage, longest: u32) -> RgbaImage {
    if longest <= MAXIMUM_BLEND_SIDE {
        return image;
    }
    let width = scaled_side(image.width(), longest);
    let height = scaled_side(image.height(), longest);
    imageops::resize(&image, width, height, FilterType::Triangle)
}

fn rounded_byte(numerator: u32, denominator: u32) -> u8 {
    let value = (numerator * 2 + denominator) / (denominator * 2);
    u8::try_from(value.min(CHANNEL_MAXIMUM)).unwrap_or(u8::MAX)
}

pub(super) fn blend_pixel(backdrop: [u8; 4], source: [u8; 4]) -> [u8; 4] {
    let [.., backdrop_alpha] = backdrop.map(u32::from);
    let [.., source_alpha] = source.map(u32::from);
    let alpha = source_alpha * CHANNEL_MAXIMUM + backdrop_alpha * (CHANNEL_MAXIMUM - source_alpha);
    if alpha == 0 {
        return [0; 4];
    }
    let mut result = [0_u8; 4];
    for ((output, back), front) in result
        .iter_mut()
        .zip(backdrop.map(u32::from))
        .zip(source.map(u32::from))
        .take(COLOR_CHANNELS)
    {
        let mixed =
            (CHANNEL_MAXIMUM - backdrop_alpha) * front + backdrop_alpha * back.abs_diff(front);
        let premultiplied =
            source_alpha * mixed + backdrop_alpha * back * (CHANNEL_MAXIMUM - source_alpha);
        *output = rounded_byte(premultiplied, alpha);
    }
    if let Some(output) = result.get_mut(ALPHA_CHANNEL) {
        *output = rounded_byte(alpha, CHANNEL_MAXIMUM);
    }
    result
}

fn pixel(image: &RgbaImage, x: i64, y: i64) -> [u8; 4] {
    match (u32::try_from(x), u32::try_from(y)) {
        (Ok(x), Ok(y)) if x < image.width() && y < image.height() => image.get_pixel(x, y).0,
        _ => [0; 4],
    }
}

fn offset(canvas: u32, side: u32) -> i64 {
    (i64::from(canvas) - i64::from(side)) / 2
}

pub(super) fn blend(previous: &RgbaImage, current: &RgbaImage) -> RgbaImage {
    let width = previous.width().max(current.width());
    let height = previous.height().max(current.height());
    let previous_offset = (
        offset(width, previous.width()),
        offset(height, previous.height()),
    );
    let current_offset = (
        offset(width, current.width()),
        offset(height, current.height()),
    );
    RgbaImage::from_fn(width, height, |x, y| {
        let (x, y) = (i64::from(x), i64::from(y));
        let backdrop = pixel(previous, x - previous_offset.0, y - previous_offset.1);
        let source = pixel(current, x - current_offset.0, y - current_offset.1);
        image::Rgba(blend_pixel(backdrop, source))
    })
}

fn into_bgra(mut image: RgbaImage) -> RgbaImage {
    for pixel in image.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    image
}

pub fn difference_image(
    previous: &RenderableImage,
    current: &RenderableImage,
) -> Option<Arc<RenderImage>> {
    let previous = decode(previous)?;
    let current = decode(current)?;
    let longest = previous
        .width()
        .max(current.width())
        .max(previous.height())
        .max(current.height());
    let blended = blend(&limited(previous, longest), &limited(current, longest));
    let frame = Frame::new(into_bgra(blended));
    Some(Arc::new(RenderImage::new(vec![frame])))
}

#[cfg(test)]
mod tests {
    use image::{Rgba, RgbaImage};

    use gpui_kit::{Image, ImageFormat};

    use super::{blend, blend_pixel, difference_image, scaled_side};
    use crate::image_diff::test_images::png;

    #[test]
    fn subtracts_opaque_colors() {
        assert_eq!(
            blend_pixel([200, 100, 0, 255], [50, 150, 255, 255]),
            [150, 50, 255, 255]
        );
        assert_eq!(
            blend_pixel([10, 20, 30, 255], [10, 20, 30, 255]),
            [0, 0, 0, 255]
        );
    }

    #[test]
    fn keeps_each_image_where_the_other_is_transparent() {
        assert_eq!(
            blend_pixel([0, 0, 0, 0], [40, 50, 60, 255]),
            [40, 50, 60, 255]
        );
        assert_eq!(
            blend_pixel([40, 50, 60, 255], [0, 0, 0, 0]),
            [40, 50, 60, 255]
        );
        assert_eq!(blend_pixel([0; 4], [0; 4]), [0; 4]);
    }

    #[test]
    fn centers_images_of_different_sizes_on_one_canvas() {
        let previous = RgbaImage::from_pixel(4, 2, Rgba([255, 255, 255, 255]));
        let current = RgbaImage::from_pixel(2, 4, Rgba([255, 0, 0, 255]));
        let blended = blend(&previous, &current);
        assert_eq!(blended.dimensions(), (4, 4));
        assert_eq!(blended.get_pixel(0, 0).0, [0, 0, 0, 0]);
        assert_eq!(blended.get_pixel(1, 0).0, [255, 0, 0, 255]);
        assert_eq!(blended.get_pixel(0, 1).0, [255, 255, 255, 255]);
        assert_eq!(blended.get_pixel(1, 1).0, [0, 255, 255, 255]);
    }

    #[test]
    fn scales_the_longest_side_down_to_the_limit() {
        assert_eq!(scaled_side(8192, 8192), 4096);
        assert_eq!(scaled_side(100, 8192), 50);
        assert_eq!(scaled_side(1, 8192), 1);
    }

    #[test]
    fn blends_two_encoded_images_into_a_bgra_frame() {
        let previous = Image::from_bytes(ImageFormat::Png, png(3, 2));
        let current = Image::from_bytes(ImageFormat::Png, png(2, 2));
        let blended = difference_image(&previous, &current).unwrap();
        let bytes = blended.as_bytes(0).unwrap();
        assert_eq!(bytes.len(), 3 * 2 * 4);
        assert_eq!(bytes.get(..4), Some([0, 0, 0, 255].as_slice()));
        let broken = Image::from_bytes(ImageFormat::Png, vec![1, 2, 3]);
        assert!(difference_image(&broken, &current).is_none());
    }
}
