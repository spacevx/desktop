use gpui_kit::App;

use super::on;
use crate::{
    actions::{OpenInExternalEditor, OpenInShell, OpenWithExternalEditor},
    integrations::{
        open_in_external_editor, open_in_shell, open_with_external_editor, selected_repository_path,
    },
};

pub(super) fn register(cx: &mut App) {
    on::<OpenInShell>(cx, |cx| {
        if let Some(path) = selected_repository_path(cx) {
            open_in_shell(&path, cx);
        }
    });
    on::<OpenInExternalEditor>(cx, |cx| {
        if let Some(path) = selected_repository_path(cx) {
            open_in_external_editor(&path, cx);
        }
    });
    on::<OpenWithExternalEditor>(cx, |cx| {
        if let Some(path) = selected_repository_path(cx) {
            open_with_external_editor(path, cx);
        }
    });
}
