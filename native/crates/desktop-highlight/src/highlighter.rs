use std::{
    collections::{BTreeMap, BTreeSet},
    ops::Range,
    sync::LazyLock,
    time::{Duration, Instant},
};

use syntect::parsing::{ParseState, ScopeStack, ScopeStackOp, SyntaxSet};

use crate::{
    HighlightError, TokenClass,
    language::{self, Dialect},
    scope_rules::ScopeRules,
};

pub const MAXIMUM_DURATION: Duration = Duration::from_secs(5);
const LINE_FEED: char = '\n';
const CARRIAGE_RETURN: char = '\r';

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TokenSpan {
    pub range: Range<usize>,
    pub class: TokenClass,
}

pub type LineTokens = Vec<TokenSpan>;

pub type FileTokens = BTreeMap<usize, LineTokens>;

#[derive(Clone, Copy, Debug)]
pub struct HighlightRequest<'a> {
    pub path: &'a str,
    pub contents: &'a str,
    pub lines: &'a BTreeSet<usize>,
}

struct Highlighter {
    syntaxes: SyntaxSet,
    rules: ScopeRules,
}

static HIGHLIGHTER: LazyLock<Highlighter> = LazyLock::new(|| Highlighter {
    syntaxes: two_face::syntax::extra_newlines(),
    rules: ScopeRules::new(),
});

pub fn content_lines(contents: &str) -> impl Iterator<Item = &str> {
    contents
        .split(LINE_FEED)
        .map(|line| line.strip_suffix(CARRIAGE_RETURN).unwrap_or(line))
}

pub fn is_highlighted(path: &str, contents: &str) -> bool {
    language::detect(path, contents).is_some()
}

pub fn highlight(request: &HighlightRequest<'_>) -> Result<FileTokens, HighlightError> {
    HIGHLIGHTER.highlight(request, Instant::now() + MAXIMUM_DURATION)
}

struct LineRun<'a> {
    stack: &'a mut ScopeStack,
    dialect: Dialect,
    length: usize,
}

impl Highlighter {
    fn highlight(
        &self,
        request: &HighlightRequest<'_>,
        deadline: Instant,
    ) -> Result<FileTokens, HighlightError> {
        let mut tokens = FileTokens::new();
        let Some(last_line) = request.lines.last().copied() else {
            return Ok(tokens);
        };
        if request.contents.is_empty() {
            return Ok(tokens);
        }
        let Some(language) = language::detect(request.path, request.contents) else {
            return Ok(tokens);
        };
        let syntax = self
            .syntaxes
            .find_syntax_by_name(language.syntax)
            .ok_or(HighlightError::MissingSyntax(language.syntax))?;
        let mut state = ParseState::new(syntax);
        let mut stack = ScopeStack::new();
        let mut buffer = String::new();
        for (index, line) in content_lines(request.contents)
            .enumerate()
            .take(last_line.saturating_add(1))
        {
            if Instant::now() > deadline {
                return Err(HighlightError::TimedOut);
            }
            buffer.clear();
            buffer.push_str(line);
            buffer.push(LINE_FEED);
            let operations = state.parse_line(&buffer, &self.syntaxes)?;
            let mut run = LineRun {
                stack: &mut stack,
                dialect: language.dialect,
                length: line.len(),
            };
            if request.lines.contains(&index) {
                let spans = self.spans(&mut run, &operations)?;
                if !spans.is_empty() {
                    tokens.insert(index, spans);
                }
            } else {
                for (_, operation) in &operations {
                    run.stack.apply(operation)?;
                }
            }
        }
        Ok(tokens)
    }

    fn spans(
        &self,
        run: &mut LineRun<'_>,
        operations: &[(usize, ScopeStackOp)],
    ) -> Result<LineTokens, HighlightError> {
        let mut spans = LineTokens::new();
        let mut start = 0;
        for (position, operation) in operations {
            let end = (*position).min(run.length);
            self.push_span(&mut spans, start..end, run);
            start = start.max(end);
            run.stack.apply(operation)?;
        }
        self.push_span(&mut spans, start..run.length, run);
        Ok(spans)
    }

    fn push_span(&self, spans: &mut LineTokens, range: Range<usize>, run: &LineRun<'_>) {
        if range.is_empty() {
            return;
        }
        let Some(class) = self.rules.classify(run.stack.as_slice(), run.dialect) else {
            return;
        };
        if let Some(last) = spans.last_mut()
            && last.class == class
            && last.range.end == range.start
        {
            last.range.end = range.end;
            return;
        }
        spans.push(TokenSpan { range, class });
    }
}

#[cfg(test)]
mod tests;
