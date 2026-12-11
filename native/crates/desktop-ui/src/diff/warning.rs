use std::rc::Rc;

use desktop_kit::tokens::Tokens;
use desktop_models::LineEndingsChange;
use desktop_state::DiffBody;
use gpui_kit::{AnyElement, IntoElement, ParentElement, Styled, div, prelude::FluentBuilder};

use super::inline::{Inline, InlineBuilder, InlineFlow};

const BIDI_MESSAGE: &str = "This diff contains bidirectional Unicode text that may be interpreted or compiled differently than what appears below. To review, open the file in an editor that reveals hidden Unicode characters. ";
const BIDI_LINK: &str = "Learn more about bidirectional Unicode characters";
const BIDI_URI: &str = "https://github.co/hiddenchars";
const LINE_ENDINGS_LINK: &str = "Git is configured to convert them";
const LINE_ENDINGS_URI: &str =
    "https://docs.github.com/get-started/git-basics/configuring-git-to-handle-line-endings";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct WarningModel {
    message: Rc<[Inline]>,
}

impl WarningModel {
    fn hidden_bidi_characters() -> Self {
        let message = InlineBuilder::default()
            .alert()
            .text(BIDI_MESSAGE)
            .link(BIDI_LINK, BIDI_URI)
            .build();
        Self { message }
    }

    fn line_endings(change: LineEndingsChange) -> Self {
        let message = InlineBuilder::default()
            .alert()
            .text(&format!(
                "This file uses '{}' line endings, but ",
                change.from.label()
            ))
            .link(LINE_ENDINGS_LINK, LINE_ENDINGS_URI)
            .text(&format!(
                " to '{}' the next time the file is checked out.",
                change.to.label()
            ))
            .build();
        Self { message }
    }

    pub(crate) fn all_of(body: &DiffBody) -> Vec<Self> {
        let DiffBody::Text(text) = body else {
            return Vec::new();
        };
        let bidi = text
            .has_hidden_bidi_characters
            .then(Self::hidden_bidi_characters);
        let line_endings = text.line_endings_change.map(Self::line_endings);
        bidi.into_iter().chain(line_endings).collect()
    }
}

pub(crate) fn container(warnings: &[WarningModel], tokens: &Tokens) -> Option<AnyElement> {
    let last = warnings.len().checked_sub(1)?;
    let items = warnings.iter().enumerate().map(|(index, warning)| {
        div()
            .when(index < last, |item| {
                item.mb(tokens.spacing)
                    .pb(tokens.spacing)
                    .border_b_1()
                    .border_color(tokens.file_warning_border_color)
            })
            .child(InlineFlow::new(
                ("diff-contents-warning", index),
                Rc::clone(&warning.message),
            ))
    });
    Some(
        div()
            .flex()
            .flex_col()
            .flex_none()
            .px(tokens.spacing_double)
            .py(tokens.spacing)
            .bg(tokens.file_warning_background_color)
            .border_b_1()
            .border_color(tokens.file_warning_border_color)
            .children(items)
            .into_any_element(),
    )
}

#[cfg(test)]
mod tests {
    use desktop_models::{LineEnding, LineEndingsChange};
    use desktop_state::{DiffBody, TextDiffRows};

    use super::{Inline, WarningModel};

    fn body(has_hidden_bidi_characters: bool, change: Option<LineEndingsChange>) -> DiffBody {
        DiffBody::Text(TextDiffRows {
            rows: Vec::new(),
            split_rows: Vec::new(),
            line_number_digits: 3,
            line_endings_change: change,
            has_hidden_bidi_characters,
        })
    }

    #[test]
    fn warns_about_bidi_characters_before_line_endings() {
        let change = LineEndingsChange {
            from: LineEnding::Lf,
            to: LineEnding::CrLf,
        };
        assert_eq!(WarningModel::all_of(&body(false, None)), Vec::new());
        assert_eq!(WarningModel::all_of(&DiffBody::Binary), Vec::new());
        let warnings = WarningModel::all_of(&body(true, Some(change)));
        assert_eq!(warnings.len(), 2);
        assert_eq!(warnings[0], WarningModel::hidden_bidi_characters());
        let words: Vec<&str> = warnings[1]
            .message
            .iter()
            .filter_map(|inline| match inline {
                Inline::Word(word) => Some(word.as_ref()),
                Inline::Reference(_)
                | Inline::Key(_)
                | Inline::Separator(_)
                | Inline::Alert
                | Inline::Link { .. }
                | Inline::PreferencesLink(..) => None,
            })
            .collect();
        assert!(words.contains(&"'LF'\u{a0}"));
        assert!(words.contains(&"'CRLF'\u{a0}"));
    }
}
