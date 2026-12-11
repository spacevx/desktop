mod highlighter;
mod language;
mod scope_rules;
mod token_class;

use syntect::parsing::{ParsingError, ScopeError};

pub use highlighter::{
    FileTokens, HighlightRequest, LineTokens, MAXIMUM_DURATION, TokenSpan, content_lines,
    highlight, is_highlighted,
};
pub use token_class::TokenClass;

#[derive(Debug, thiserror::Error)]
pub enum HighlightError {
    #[error("the syntax definition {0} is missing")]
    MissingSyntax(&'static str),
    #[error("the file could not be parsed: {0}")]
    Parsing(#[from] ParsingError),
    #[error("the scope stack is inconsistent: {0}")]
    Scope(#[from] ScopeError),
    #[error("highlighting took longer than {} seconds", MAXIMUM_DURATION.as_secs())]
    TimedOut,
}
