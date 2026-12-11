use desktop_models::ImageDiffType;
use desktop_state::{AppState, ImageDiffSettings};
use gpui_kit::Context;

const REPOSITORY: &str = "image-samples";
const MODIFIED_PNG: &str = "Modified+images/octocat.png";

struct ImageScene {
    name: &'static str,
    file: &'static str,
    kind: ImageDiffType,
}

const fn scene(name: &'static str, file: &'static str, kind: ImageDiffType) -> ImageScene {
    ImageScene { name, file, kind }
}

const SCENES: &[ImageScene] = &[
    scene("image-two-up", MODIFIED_PNG, ImageDiffType::TwoUp),
    scene("image-swipe", MODIFIED_PNG, ImageDiffType::Swipe),
    scene("image-onion-skin", MODIFIED_PNG, ImageDiffType::OnionSkin),
    scene("image-difference", MODIFIED_PNG, ImageDiffType::Difference),
    scene(
        "image-jpeg",
        "Modified+images/photo.jpg",
        ImageDiffType::TwoUp,
    ),
    scene(
        "image-jpeg-difference",
        "Modified+images/photo.jpg",
        ImageDiffType::Difference,
    ),
    scene(
        "image-new",
        "Untracked+images/new.png",
        ImageDiffType::TwoUp,
    ),
    scene(
        "image-deleted",
        "Deleted+images/removed.png",
        ImageDiffType::TwoUp,
    ),
    scene(
        "image-unsupported",
        "Untracked+images/unsupported.avif",
        ImageDiffType::TwoUp,
    ),
    scene(
        "image-svg",
        "Modified+images/logo.svg",
        ImageDiffType::TwoUp,
    ),
    scene(
        "image-submodule",
        "Modified+vendor/library",
        ImageDiffType::TwoUp,
    ),
];

pub(crate) fn apply(name: &str, state: &mut AppState, cx: &mut Context<'_, AppState>) -> bool {
    let Some(scene) = SCENES.iter().find(|scene| scene.name == name) else {
        return false;
    };
    ImageDiffSettings::global(cx).update(cx, |settings, cx| settings.set_kind(scene.kind, cx));
    crate::select_repository_named(state, REPOSITORY, cx);
    if let Some(repository) = state.selected_repository().cloned() {
        let ids = vec![scene.file.to_owned()];
        repository.update(cx, |repository, cx| repository.select_files(ids, cx));
    }
    true
}
