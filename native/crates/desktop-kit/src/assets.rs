use std::borrow::Cow;

use gpui_kit::{AssetSource, Result, SharedString};

use crate::icons;

pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        Ok(icons::document(path).map(|document| Cow::Borrowed(document.as_bytes())))
    }

    fn list(&self, _path: &str) -> Result<Vec<SharedString>> {
        Ok(Vec::new())
    }
}
