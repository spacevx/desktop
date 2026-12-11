use std::borrow::Cow;

use desktop_state::{ChangesFilterVisibility, Integrations};
use gpui_kit::App;

use super::{availability::MenuContext, definition::ItemDefinition};
use crate::actions::Command;

const SHOW_CHANGES_FILTER: &str = "Show Toggle Chan&ges Filter";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct IntegrationLabels {
    pub(crate) editor: Option<String>,
    pub(crate) shell: Option<&'static str>,
}

impl IntegrationLabels {
    pub(super) fn read(cx: &App) -> Self {
        Integrations::try_global(cx).map_or_else(Self::default, |integrations| {
            let integrations = integrations.read(cx);
            Self {
                editor: integrations.editor_label().map(str::to_owned),
                shell: integrations.shell_label(),
            }
        })
    }

    fn label(&self, command: Command) -> Option<String> {
        if command == Command::OpenInShell {
            Some(format!("O&pen in {}", self.shell.unwrap_or("shell")))
        } else if command == Command::OpenInExternalEditor {
            let editor = self.editor.as_deref().unwrap_or("external editor");
            Some(format!("&Open in {editor}"))
        } else {
            None
        }
    }
}

pub(super) fn item_label(item: &ItemDefinition, context: &MenuContext) -> Cow<'static, str> {
    if item.command == Command::ToggleChangesFilter
        && context.changes_filter == ChangesFilterVisibility::Hidden
    {
        Cow::Borrowed(SHOW_CHANGES_FILTER)
    } else if item.command == Command::UpdateFromDefaultBranch {
        context.contribution_target.label()
    } else if let Some(label) = context.integrations.label(item.command) {
        Cow::Owned(label)
    } else {
        Cow::Borrowed(context.label(item))
    }
}

#[cfg(test)]
mod tests {
    use desktop_state::ChangesFilterVisibility;

    use super::{IntegrationLabels, item_label};
    use crate::{
        actions::Command,
        app_menu::{availability::MenuContext, definition::item_for},
    };

    #[test]
    fn names_the_changes_filter_action_after_its_visibility() {
        let item = item_for(Command::ToggleChangesFilter).unwrap();
        let shown = MenuContext::default();
        let hidden = MenuContext {
            changes_filter: ChangesFilterVisibility::Hidden,
            ..MenuContext::default()
        };
        assert_eq!(item_label(item, &shown), "Hide Toggle Chan&ges Filter");
        assert_eq!(item_label(item, &hidden), "Show Toggle Chan&ges Filter");
    }

    #[test]
    fn names_the_selected_editor_and_shell() {
        let shell = item_for(Command::OpenInShell).unwrap();
        let editor = item_for(Command::OpenInExternalEditor).unwrap();
        let unnamed = MenuContext::default();
        assert_eq!(item_label(shell, &unnamed), "O&pen in shell");
        assert_eq!(item_label(editor, &unnamed), "&Open in external editor");
        let named = MenuContext {
            integrations: IntegrationLabels {
                editor: Some("Visual Studio Code".to_owned()),
                shell: Some("Command Prompt"),
            },
            ..MenuContext::default()
        };
        assert_eq!(item_label(shell, &named), "O&pen in Command Prompt");
        assert_eq!(item_label(editor, &named), "&Open in Visual Studio Code");
    }
}
