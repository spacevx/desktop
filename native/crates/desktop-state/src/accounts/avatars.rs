use std::sync::Arc;

use desktop_github::{HttpClient, fetch_avatar};
use gpui_kit::{Image, ImageFormat};

use crate::StateError;

const PNG_SIGNATURE: &[u8] = b"\x89PNG";
const JPEG_SIGNATURE: &[u8] = b"\xff\xd8\xff";
const GIF_SIGNATURE: &[u8] = b"GIF8";
const RIFF_SIGNATURE: &[u8] = b"RIFF";
const WEBP_SIGNATURE: &[u8] = b"WEBP";
const WEBP_SIGNATURE_OFFSET: usize = 8;
const AVATAR_SIZE_PARAMETER: &str = "s=64";
const GITHUB_AVATAR_HOST: &str = "avatars.githubusercontent.com";

pub(crate) fn image_format(bytes: &[u8]) -> Option<ImageFormat> {
    if bytes.starts_with(PNG_SIGNATURE) {
        return Some(ImageFormat::Png);
    }
    if bytes.starts_with(JPEG_SIGNATURE) {
        return Some(ImageFormat::Jpeg);
    }
    if bytes.starts_with(GIF_SIGNATURE) {
        return Some(ImageFormat::Gif);
    }
    let is_webp = bytes.starts_with(RIFF_SIGNATURE)
        && bytes
            .get(WEBP_SIGNATURE_OFFSET..)
            .is_some_and(|rest| rest.starts_with(WEBP_SIGNATURE));
    is_webp.then_some(ImageFormat::Webp)
}

pub(crate) fn sized_avatar_url(url: &str) -> String {
    if !url.contains(GITHUB_AVATAR_HOST) {
        return url.to_owned();
    }
    let separator = if url.contains('?') { '&' } else { '?' };
    format!("{url}{separator}{AVATAR_SIZE_PARAMETER}")
}

pub(crate) fn load_avatar(http: &dyn HttpClient, url: &str) -> Result<Arc<Image>, StateError> {
    let bytes = fetch_avatar(http, &sized_avatar_url(url))
        .map_err(|error| StateError::Message(error.to_string()))?;
    let format = image_format(&bytes)
        .ok_or_else(|| StateError::Message("The avatar is not a supported image.".to_owned()))?;
    Ok(Arc::new(Image::from_bytes(format, bytes)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_avatar_formats() {
        assert_eq!(image_format(b"\x89PNG\r\n"), Some(ImageFormat::Png));
        assert_eq!(image_format(b"\xff\xd8\xff\xe0"), Some(ImageFormat::Jpeg));
        assert_eq!(image_format(b"GIF89a"), Some(ImageFormat::Gif));
        assert_eq!(
            image_format(b"RIFF\0\0\0\0WEBPVP8"),
            Some(ImageFormat::Webp)
        );
        assert_eq!(image_format(b"<html>"), None);
    }

    #[test]
    fn requests_small_github_avatars() {
        assert_eq!(
            sized_avatar_url("https://avatars.githubusercontent.com/u/1?v=4"),
            "https://avatars.githubusercontent.com/u/1?v=4&s=64"
        );
        assert_eq!(
            sized_avatar_url("https://ghe.example.com/avatars/u/1"),
            "https://ghe.example.com/avatars/u/1"
        );
    }
}
