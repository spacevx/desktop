use std::path::PathBuf;

use crate::integrations::error::EditorError;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FoundEditor {
    pub editor: String,
    pub path: PathBuf,
}

pub fn find_editor_or_default<'a>(
    editors: &'a [FoundEditor],
    name: Option<&str>,
) -> Result<Option<&'a FoundEditor>, EditorError> {
    let Some(first) = editors.first() else {
        return Ok(None);
    };
    match name.filter(|name| !name.is_empty()) {
        Some(name) => editors
            .iter()
            .find(|found| found.editor == name)
            .map(Some)
            .ok_or_else(|| EditorError::EditorNotFound(name.to_owned())),
        None => Ok(Some(first)),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelectedEditor {
    pub name: Option<String>,
    pub should_remember: bool,
}

pub fn selected_editor_after_detection(
    editors: &[FoundEditor],
    stored: Option<&str>,
) -> SelectedEditor {
    if let Some(stored) =
        stored.filter(|stored| editors.iter().any(|found| found.editor == *stored))
    {
        return SelectedEditor {
            name: Some(stored.to_owned()),
            should_remember: false,
        };
    }
    match editors.first() {
        Some(first) => SelectedEditor {
            name: Some(first.editor.clone()),
            should_remember: true,
        },
        None => SelectedEditor {
            name: None,
            should_remember: false,
        },
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::{
        FoundEditor, SelectedEditor, find_editor_or_default, selected_editor_after_detection,
    };
    use crate::integrations::error::EditorError;

    fn found(name: &str) -> FoundEditor {
        FoundEditor {
            editor: name.to_owned(),
            path: PathBuf::from(format!(r"C:\{name}.exe")),
        }
    }

    #[test]
    fn finds_the_named_editor_or_the_first_one() {
        let editors = [found("Zed"), found("Cursor")];
        assert_eq!(find_editor_or_default(&[], Some("Zed")), Ok(None));
        assert_eq!(
            find_editor_or_default(&editors, None),
            Ok(Some(&editors[0]))
        );
        assert_eq!(
            find_editor_or_default(&editors, Some("Cursor")),
            Ok(Some(&editors[1]))
        );
        assert_eq!(
            find_editor_or_default(&editors, Some("Atom")),
            Err(EditorError::EditorNotFound("Atom".to_owned()))
        );
    }

    #[test]
    fn keeps_an_installed_choice_and_otherwise_remembers_the_first_editor() {
        let editors = [found("Zed"), found("Cursor")];
        assert_eq!(
            selected_editor_after_detection(&editors, Some("Cursor")),
            SelectedEditor {
                name: Some("Cursor".to_owned()),
                should_remember: false,
            }
        );
        assert_eq!(
            selected_editor_after_detection(&editors, Some("Atom")),
            SelectedEditor {
                name: Some("Zed".to_owned()),
                should_remember: true,
            }
        );
        assert_eq!(
            selected_editor_after_detection(&[], Some("Atom")),
            SelectedEditor {
                name: None,
                should_remember: false,
            }
        );
    }
}
