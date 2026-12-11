use std::{ops::Range, sync::Arc};

use desktop_kit::tokens::{Tokens, diff as metrics};
use desktop_models::Diff;
use desktop_state::{DiffRow, DiffSyntax, LineStyle, SyntaxSpan, TokenClass, styled_ranges};
use gpui_kit::{App, HighlightStyle, Rgba, SharedString, StyledText, UnderlineStyle};

use super::ChangesPane;

pub(super) type PendingSyntax = (Arc<Diff>, Arc<DiffSyntax>);

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct LineColors {
    pub(super) text: Rgba,
    pub(super) changed_background: Rgba,
}

const fn syntax_color(class: TokenClass, tokens: &Tokens) -> Option<Rgba> {
    match class {
        TokenClass::Variable => Some(tokens.syntax_variable_color),
        TokenClass::AltVariable => Some(tokens.syntax_alt_variable_color),
        TokenClass::Keyword => Some(tokens.syntax_keyword_color),
        TokenClass::Atom => Some(tokens.syntax_atom_color),
        TokenClass::Quote => Some(tokens.syntax_quote_color),
        TokenClass::Comment | TokenClass::Meta => Some(tokens.syntax_comment_color),
        TokenClass::String | TokenClass::AltString => Some(tokens.syntax_string_color),
        TokenClass::Qualifier => Some(tokens.syntax_qualifier_color),
        TokenClass::Type => Some(tokens.syntax_type_color),
        TokenClass::Tag => Some(tokens.syntax_tag_color),
        TokenClass::Attribute => Some(tokens.syntax_attribute_color),
        TokenClass::Link => Some(tokens.syntax_link_color),
        TokenClass::Header => Some(tokens.syntax_header_color),
        TokenClass::Number
        | TokenClass::Def
        | TokenClass::Property
        | TokenClass::Builtin
        | TokenClass::Bracket
        | TokenClass::Operator => None,
    }
}

fn syntax_style(class: TokenClass, tokens: &Tokens) -> Option<HighlightStyle> {
    let color = syntax_color(class, tokens)?;
    let underline = match class {
        TokenClass::Link => Some(UnderlineStyle {
            thickness: metrics::SYNTAX_LINK_UNDERLINE_THICKNESS,
            ..UnderlineStyle::default()
        }),
        TokenClass::Variable
        | TokenClass::AltVariable
        | TokenClass::Keyword
        | TokenClass::Atom
        | TokenClass::Number
        | TokenClass::Def
        | TokenClass::Comment
        | TokenClass::Meta
        | TokenClass::String
        | TokenClass::AltString
        | TokenClass::Property
        | TokenClass::Qualifier
        | TokenClass::Type
        | TokenClass::Builtin
        | TokenClass::Bracket
        | TokenClass::Operator
        | TokenClass::Tag
        | TokenClass::Attribute
        | TokenClass::Header
        | TokenClass::Quote => None,
    };
    Some(HighlightStyle {
        color: Some(color.into()),
        underline,
        ..HighlightStyle::default()
    })
}

fn changed_style(colors: LineColors) -> HighlightStyle {
    HighlightStyle {
        color: Some(colors.text.into()),
        background_color: Some(colors.changed_background.into()),
        ..HighlightStyle::default()
    }
}

pub(super) fn highlighted_text(
    content: &SharedString,
    syntax: Option<&[SyntaxSpan]>,
    changed: Option<Range<usize>>,
    colors: LineColors,
    tokens: &Tokens,
) -> StyledText {
    let highlights =
        styled_ranges(content, syntax.unwrap_or_default(), changed).filter_map(|(range, style)| {
            let style = match style {
                LineStyle::Syntax(class) => syntax_style(class, tokens)?,
                LineStyle::Changed => changed_style(colors),
            };
            Some((range, style))
        });
    StyledText::new(content.clone()).with_highlights(highlights)
}

impl ChangesPane {
    pub(super) fn synchronize_syntax(&mut self, cx: &App) {
        let changes = self.repository.read(cx).changes();
        let (Some(diff), Some(syntax)) = (changes.diff().cloned(), changes.syntax().cloned())
        else {
            self.syntax = None;
            self.pending_syntax = None;
            return;
        };
        let is_shown = self
            .shown
            .as_ref()
            .is_some_and(|shown| Arc::ptr_eq(&shown.diff, &diff));
        let is_kept = self
            .syntax
            .as_ref()
            .is_some_and(|current| Arc::ptr_eq(current, &syntax));
        if is_shown || is_kept {
            self.syntax = Some(syntax);
            self.pending_syntax = None;
        } else {
            self.syntax = None;
            self.pending_syntax = Some((diff, syntax));
        }
    }

    pub(super) fn adopt_pending_syntax(&mut self) {
        let Some(shown) = &self.shown else {
            return;
        };
        let pending = self
            .pending_syntax
            .take_if(|(diff, _)| Arc::ptr_eq(diff, &shown.diff));
        if let Some((_, syntax)) = pending {
            self.syntax = Some(syntax);
        }
    }

    pub(super) fn row_syntax(&self, row: &DiffRow) -> Option<&[SyntaxSpan]> {
        self.syntax.as_deref().and_then(|syntax| syntax.row(row))
    }
}
