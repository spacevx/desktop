use desktop_state::AppState;
use gpui_kit::Context;

struct DiffScene {
    name: &'static str,
    repository: &'static str,
    files: &'static [&'static str],
}

const MAIN: &str = "desktop-fixture";
const SAMPLES: &str = "diff-samples";

const fn scene(
    name: &'static str,
    repository: &'static str,
    files: &'static [&'static str],
) -> DiffScene {
    DiffScene {
        name,
        repository,
        files,
    }
}

const SCENES: &[DiffScene] = &[
    scene("diff-modified", MAIN, &["Modified+README.md"]),
    scene("diff-image", MAIN, &["Modified+assets/logo.png"]),
    scene("diff-binary", SAMPLES, &["Modified+data.bin"]),
    scene("diff-renamed", MAIN, &["Renamed+new_name.txt+old_name.txt"]),
    scene("diff-new", MAIN, &["Untracked+notes/todo.txt"]),
    scene("diff-deleted", MAIN, &["Deleted+docs/guide.md"]),
    scene(
        "diff-long-path",
        MAIN,
        &[
            "Modified+crates/desktop-ui/src/changes/a_rather_long_module_name/another_long_directory/file.rs",
        ],
    ),
    scene(
        "diff-multiple",
        MAIN,
        &[
            "Modified+README.md",
            "Modified+src/main.rs",
            "Untracked+notes/todo.txt",
        ],
    ),
    scene("diff-long", SAMPLES, &["Modified+src/long.rs"]),
    scene("diff-wide", SAMPLES, &["Modified+wide.txt"]),
    scene("diff-no-newline", SAMPLES, &["Modified+no_newline.txt"]),
    scene("diff-tabs", SAMPLES, &["Modified+tabs.go"]),
    scene("diff-bidi", SAMPLES, &["Modified+bidi.txt"]),
    scene("diff-large", SAMPLES, &["Modified+huge.txt"]),
    scene("diff-empty", SAMPLES, &["Untracked+empty.txt"]),
    scene("diff-line-endings", SAMPLES, &["Modified+endings.txt"]),
    scene(
        "diff-renamed-changed",
        SAMPLES,
        &["Renamed+moved_to.txt+moved_from.txt"],
    ),
    scene("clean-push", "clean-ahead", &[]),
    scene("clean-pull", "clean-behind", &[]),
    scene("clean-publish", "clean-unpublished", &[]),
];

pub(crate) fn apply(name: &str, state: &mut AppState, cx: &mut Context<'_, AppState>) {
    let Some(scene) = SCENES.iter().find(|scene| scene.name == name) else {
        return;
    };
    crate::select_repository_named(state, scene.repository, cx);
    if scene.files.is_empty() {
        return;
    }
    if let Some(repository) = state.selected_repository().cloned() {
        let ids = scene.files.iter().map(|id| (*id).to_owned()).collect();
        repository.update(cx, |repository, cx| repository.select_files(ids, cx));
    }
}
