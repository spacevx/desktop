use desktop_state::AppState;
use gpui_kit::Context;

const SAMPLES: &str = "highlight-samples";

const SCENES: &[(&str, &str, &str)] = &[
    ("highlight-typescript", SAMPLES, "Modified+src/describe.ts"),
    ("highlight-stylesheet", SAMPLES, "Modified+styles/diff.scss"),
    ("highlight-python", SAMPLES, "Modified+scripts/arguments.py"),
    ("highlight-markdown", SAMPLES, "Modified+README.md"),
    ("highlight-html", SAMPLES, "Modified+index.html"),
    ("highlight-rust", "desktop-fixture", "Modified+src/main.rs"),
    ("highlight-tabs", "diff-samples", "Modified+tabs.go"),
];

pub(crate) fn apply(name: &str, state: &mut AppState, cx: &mut Context<'_, AppState>) -> bool {
    let Some((_, repository, file)) = SCENES.iter().find(|(scene, _, _)| *scene == name) else {
        return false;
    };
    crate::select_repository_named(state, repository, cx);
    if let Some(selected) = state.selected_repository().cloned() {
        let ids = vec![(*file).to_owned()];
        selected.update(cx, |selected, cx| selected.select_files(ids, cx));
    }
    true
}
