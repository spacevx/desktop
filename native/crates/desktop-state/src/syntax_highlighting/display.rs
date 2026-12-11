use desktop_highlight::TokenSpan;

use super::SyntaxSpan;
use crate::diff_rows::TAB_STOP;

const TAB: char = '\t';

fn display_offsets(line: &str) -> Vec<usize> {
    let mut offsets = Vec::with_capacity(line.len().saturating_add(1));
    let mut displayed = 0;
    let mut column = 0;
    for character in line.chars() {
        offsets.extend(std::iter::repeat_n(displayed, character.len_utf8()));
        if character == TAB {
            let width = TAB_STOP - column % TAB_STOP;
            displayed += width;
            column += width;
        } else {
            displayed += character.len_utf8();
            column += 1;
        }
    }
    offsets.push(displayed);
    offsets
}

pub(super) fn display_spans(line: &str, spans: &[TokenSpan]) -> Box<[SyntaxSpan]> {
    let offsets = display_offsets(line);
    spans
        .iter()
        .filter_map(|span| {
            let start = *offsets.get(span.range.start)?;
            let end = *offsets.get(span.range.end)?;
            (start < end).then_some(SyntaxSpan {
                range: start..end,
                class: span.class,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use desktop_highlight::{TokenClass, TokenSpan};

    use super::display_spans;

    fn span(range: std::ops::Range<usize>) -> TokenSpan {
        TokenSpan {
            range,
            class: TokenClass::String,
        }
    }

    #[test]
    fn moves_the_spans_after_expanded_tabs() {
        let line = "\tx\t\"é\"";
        let spans = display_spans(line, &[span(1..2), span(3..7)]);
        let ranges: Vec<_> = spans.iter().map(|span| span.range.clone()).collect();
        assert_eq!(ranges, [8..9, 16..20]);
    }

    #[test]
    fn keeps_the_spans_of_lines_without_tabs() {
        let spans = display_spans("let a = 1;", &[span(0..3)]);
        assert_eq!(spans.first().map(|span| span.range.clone()), Some(0..3));
    }

    #[test]
    fn drops_spans_outside_of_the_line() {
        assert!(display_spans("ab", &[span(1..9)]).is_empty());
    }
}
