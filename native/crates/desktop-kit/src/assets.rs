use std::borrow::Cow;

use gpui_kit::{AssetSource, Result, SharedString};

use crate::{icons, illustrations};

pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        let document = icons::document(path)
            .map(str::as_bytes)
            .or_else(|| illustrations::document(path));
        Ok(document.map(Cow::Borrowed))
    }

    fn list(&self, _path: &str) -> Result<Vec<SharedString>> {
        Ok(Vec::new())
    }
}
