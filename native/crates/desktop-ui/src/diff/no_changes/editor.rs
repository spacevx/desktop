use desktop_state::{Integrations, PreferencesTab, RepositoryState, open_in_editor_label};
use gpui_kit::{App, Entity};

use super::{CONTROL, SHIFT};
use crate::{
    diff::{
        inline::InlineBuilder,
        suggested_action::{ActionText, GroupPosition, SuggestedAction},
    },
    integrations::open_in_external_editor,
};

const OPTIONS_LABEL: &str = "Options";

pub(super) fn editor_text(editor: Option<&str>) -> ActionText {
    ActionText {
        title: "Open the repository in your external editor".into(),
        description: Some(
            InlineBuilder::default()
                .text("Select your editor in ")
                .preferences_link(OPTIONS_LABEL, PreferencesTab::Integrations)
                .build(),
        ),
        discoverability: InlineBuilder::default()
            .text("Repository menu or ")
            .shortcut(&[CONTROL, SHIFT, "A"])
            .build(),
        button: open_in_editor_label(editor).into(),
    }
}

pub(super) fn available_editor_text(cx: &App) -> Option<ActionText> {
    let integrations = Integrations::try_global(cx)?.read(cx);
    integrations
        .is_external_editor_available()
        .then(|| editor_text(integrations.editor_label()))
}

pub(super) fn editor_row(
    text: ActionText,
    position: GroupPosition,
    repository: &Entity<RepositoryState>,
) -> SuggestedAction {
    let repository = repository.clone();
    SuggestedAction::new("suggested-editor-action", text)
        .position(position)
        .on_click(move |_, _, cx| {
            let path = repository
                .read(cx)
                .repository()
                .path
                .as_path()
                .to_path_buf();
            open_in_external_editor(&path, cx);
        })
}

#[cfg(test)]
mod tests {
    use desktop_state::PreferencesTab;

    use super::editor_text;
    use crate::diff::inline::Inline;

    #[test]
    fn names_the_editor_on_the_button() {
        let text = editor_text(Some("Visual Studio Code"));
        assert_eq!(text.button.as_ref(), "Open in Visual Studio Code");
        assert_eq!(editor_text(None).button.as_ref(), "Open in external editor");
        assert_eq!(
            text.description.as_deref().and_then(<[Inline]>::last),
            Some(&Inline::PreferencesLink(
                "Options".into(),
                PreferencesTab::Integrations
            ))
        );
        assert_eq!(
            text.discoverability.as_ref().last(),
            Some(&Inline::Key("A"))
        );
    }
}
