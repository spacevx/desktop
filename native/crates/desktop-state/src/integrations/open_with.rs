use std::path::PathBuf;

use super::{
    CustomIntegration, EditorChoice, TARGET_PATH_ARGUMENT, has_target_path_argument,
    parse_command_line_arguments,
};

pub const CONFIGURE_CUSTOM_EDITOR_LABEL: &str = "Configure custom editor…";
pub const INVALID_PATH_MESSAGE: &str = "This path does not appear to be a valid executable.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArgumentsProblem {
    MissingTargetPath,
}

impl ArgumentsProblem {
    pub fn message(self) -> String {
        match self {
            Self::MissingTargetPath => format!(
                "Arguments must include the target path placeholder ({TARGET_PATH_ARGUMENT})."
            ),
        }
    }
}

pub fn arguments_problem(arguments: &str) -> Option<ArgumentsProblem> {
    if has_target_path_argument(&parse_command_line_arguments(arguments)) {
        None
    } else {
        Some(ArgumentsProblem::MissingTargetPath)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Selection {
    Nothing,
    Detected(usize),
    Custom,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpenWithSelection {
    editors: Vec<String>,
    selection: Selection,
}

impl OpenWithSelection {
    pub const fn loading() -> Self {
        Self {
            editors: Vec::new(),
            selection: Selection::Nothing,
        }
    }

    pub fn detected(editors: Vec<String>) -> Self {
        let selection = if editors.is_empty() {
            Selection::Custom
        } else {
            Selection::Detected(0)
        };
        Self { editors, selection }
    }

    pub fn options(&self) -> Vec<String> {
        let mut options = self.editors.clone();
        options.push(CONFIGURE_CUSTOM_EDITOR_LABEL.to_owned());
        options
    }

    pub fn selected_index(&self) -> Option<usize> {
        match self.selection {
            Selection::Nothing => None,
            Selection::Detected(index) => Some(index),
            Selection::Custom => Some(self.editors.len()),
        }
    }

    pub fn select_index(&mut self, index: usize) {
        self.selection = if index < self.editors.len() {
            Selection::Detected(index)
        } else {
            Selection::Custom
        };
    }

    pub const fn is_custom(&self) -> bool {
        matches!(self.selection, Selection::Custom)
    }

    pub fn choice(&self, custom_path: Option<&PathBuf>, arguments: &str) -> Option<EditorChoice> {
        match self.selection {
            Selection::Nothing => None,
            Selection::Detected(index) => {
                self.editors.get(index).cloned().map(EditorChoice::Detected)
            }
            Selection::Custom => {
                custom_path
                    .filter(|path| !path.as_os_str().is_empty())
                    .map(|path| {
                        EditorChoice::Custom(CustomIntegration {
                            path: path.clone(),
                            arguments: arguments.to_owned(),
                        })
                    })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::{
        ArgumentsProblem, CONFIGURE_CUSTOM_EDITOR_LABEL, OpenWithSelection, arguments_problem,
    };
    use crate::{CustomIntegration, EditorChoice};

    #[test]
    fn selects_the_first_editor_or_the_custom_form() {
        let selection = OpenWithSelection::detected(vec!["Zed".to_owned(), "Cursor".to_owned()]);
        assert_eq!(
            selection.options(),
            ["Zed", "Cursor", CONFIGURE_CUSTOM_EDITOR_LABEL]
        );
        assert_eq!(selection.selected_index(), Some(0));
        assert_eq!(
            selection.choice(None, ""),
            Some(EditorChoice::Detected("Zed".to_owned()))
        );
        let none = OpenWithSelection::detected(Vec::new());
        assert!(none.is_custom());
        assert_eq!(none.selected_index(), Some(0));
        assert_eq!(OpenWithSelection::loading().choice(None, ""), None);
    }

    #[test]
    fn opens_a_custom_editor_only_once_a_valid_path_was_given() {
        let mut selection = OpenWithSelection::detected(vec!["Zed".to_owned()]);
        selection.select_index(1);
        assert!(selection.is_custom());
        assert_eq!(selection.choice(None, "%TARGET_PATH%"), None);
        let path = PathBuf::from(r"C:\e.exe");
        assert_eq!(
            selection.choice(Some(&path), "-n %TARGET_PATH%"),
            Some(EditorChoice::Custom(CustomIntegration {
                path,
                arguments: "-n %TARGET_PATH%".to_owned(),
            }))
        );
    }

    #[test]
    fn requires_the_target_path_placeholder() {
        assert_eq!(arguments_problem("--wait %TARGET_PATH%"), None);
        assert_eq!(
            arguments_problem("--wait"),
            Some(ArgumentsProblem::MissingTargetPath)
        );
        assert_eq!(
            ArgumentsProblem::MissingTargetPath.message(),
            "Arguments must include the target path placeholder (%TARGET_PATH%)."
        );
    }
}
