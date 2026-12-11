use desktop_models::ImageDiffType;
use desktop_storage::preferences;
use gpui_kit::{App, AppContext, Context, Entity, Global};

use crate::{Services, StateError, Storage};

const IMAGE_DIFF_TYPE_KEY: &str = "image-diff-type";
const DEFAULT_IMAGE_DIFF_TYPE: ImageDiffType = ImageDiffType::TwoUp;

pub const IMAGE_DIFF_TYPES: [ImageDiffType; 4] = [
    ImageDiffType::TwoUp,
    ImageDiffType::Swipe,
    ImageDiffType::OnionSkin,
    ImageDiffType::Difference,
];

pub fn image_diff_type_index(kind: ImageDiffType) -> usize {
    IMAGE_DIFF_TYPES
        .iter()
        .position(|candidate| *candidate == kind)
        .unwrap_or_default()
}

pub fn image_diff_type_at(index: usize) -> Option<ImageDiffType> {
    IMAGE_DIFF_TYPES.get(index).copied()
}

fn stored_index(kind: ImageDiffType) -> i64 {
    i64::try_from(image_diff_type_index(kind)).unwrap_or_default()
}

fn load(storage: &Storage) -> Result<ImageDiffType, StateError> {
    let stored = storage.run(|database| preferences::get_integer(database, IMAGE_DIFF_TYPE_KEY))?;
    Ok(stored
        .and_then(|index| usize::try_from(index).ok())
        .and_then(image_diff_type_at)
        .unwrap_or(DEFAULT_IMAGE_DIFF_TYPE))
}

pub struct ImageDiffSettings {
    kind: ImageDiffType,
    storage: Option<Storage>,
}

struct GlobalImageDiffSettings(Entity<ImageDiffSettings>);

impl Global for GlobalImageDiffSettings {}

impl ImageDiffSettings {
    pub fn global(cx: &mut App) -> Entity<Self> {
        if let Some(settings) = cx.try_global::<GlobalImageDiffSettings>() {
            return settings.0.clone();
        }
        let storage = cx
            .try_global::<Services>()
            .map(|services| services.storage.clone());
        let kind = storage.as_ref().map_or(DEFAULT_IMAGE_DIFF_TYPE, |storage| {
            load(storage).unwrap_or_else(|error| {
                log::error!("Could not read the image diff type: {error}");
                DEFAULT_IMAGE_DIFF_TYPE
            })
        });
        let settings = cx.new(|_| Self { kind, storage });
        cx.set_global(GlobalImageDiffSettings(settings.clone()));
        settings
    }

    pub const fn kind(&self) -> ImageDiffType {
        self.kind
    }

    pub fn set_kind(&mut self, kind: ImageDiffType, cx: &mut Context<'_, Self>) {
        if self.kind == kind {
            return;
        }
        self.kind = kind;
        if let Some(storage) = &self.storage {
            let stored = storage.run(|database| {
                preferences::set_integer(database, IMAGE_DIFF_TYPE_KEY, stored_index(kind))
            });
            if let Err(error) = stored {
                log::error!("Could not remember the image diff type: {error}");
            }
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use desktop_models::ImageDiffType;
    use desktop_storage::Database;

    use super::{IMAGE_DIFF_TYPES, image_diff_type_at, image_diff_type_index, load, stored_index};
    use crate::Storage;

    #[test]
    fn numbers_the_types_as_desktop_stores_them() {
        assert_eq!(stored_index(ImageDiffType::TwoUp), 0);
        assert_eq!(stored_index(ImageDiffType::Difference), 3);
        for (index, kind) in IMAGE_DIFF_TYPES.iter().enumerate() {
            assert_eq!(image_diff_type_index(*kind), index);
            assert_eq!(image_diff_type_at(index), Some(*kind));
        }
        assert_eq!(image_diff_type_at(4), None);
    }

    #[test]
    fn falls_back_to_two_up_without_a_valid_stored_value() {
        let storage = Storage::new(Database::open_in_memory().unwrap());
        assert_eq!(load(&storage).unwrap(), ImageDiffType::TwoUp);
        storage
            .run(|database| {
                desktop_storage::preferences::set_integer(database, "image-diff-type", 2)
            })
            .unwrap();
        assert_eq!(load(&storage).unwrap(), ImageDiffType::OnionSkin);
        storage
            .run(|database| {
                desktop_storage::preferences::set_integer(database, "image-diff-type", 9)
            })
            .unwrap();
        assert_eq!(load(&storage).unwrap(), ImageDiffType::TwoUp);
    }
}
