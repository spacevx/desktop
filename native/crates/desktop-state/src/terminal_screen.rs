mod grid;
mod sgr;
mod style;

use self::grid::Grid;

pub use self::style::{TerminalAttribute, TerminalAttributes, TerminalColor, TerminalStyle};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TerminalRun {
    pub text: String,
    pub style: TerminalStyle,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TerminalLine {
    pub runs: Vec<TerminalRun>,
}

impl TerminalLine {
    pub fn text(&self) -> String {
        self.runs.iter().map(|run| run.text.as_str()).collect()
    }

    pub fn width(&self) -> usize {
        self.runs.iter().map(|run| run.text.chars().count()).sum()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TerminalChange {
    pub removed_lines: usize,
    pub first_changed_line: usize,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TerminalPoint {
    pub line: usize,
    pub column: usize,
}

pub struct TerminalScreen {
    parser: vte::Parser,
    grid: Grid,
    lines: Vec<TerminalLine>,
}

impl TerminalScreen {
    pub fn new(columns: usize) -> Self {
        Self {
            parser: vte::Parser::new(),
            grid: Grid::new(columns),
            lines: vec![TerminalLine::default()],
        }
    }

    pub fn feed(&mut self, bytes: &[u8]) -> TerminalChange {
        self.parser.advance(&mut self.grid, bytes);
        let removed = self.grid.trim_scrollback();
        self.lines.drain(..removed.min(self.lines.len()));
        let dirty = self.grid.take_dirty_from().min(self.lines.len());
        self.lines.truncate(dirty);
        self.lines.extend(self.grid.lines_from(dirty));
        TerminalChange {
            removed_lines: removed,
            first_changed_line: dirty,
        }
    }

    pub fn lines(&self) -> &[TerminalLine] {
        &self.lines
    }

    pub fn columns(&self) -> usize {
        self.grid.columns()
    }

    pub fn plain_text(&self) -> String {
        let last = self.lines.len().saturating_sub(1);
        let end = TerminalPoint {
            line: last,
            column: usize::MAX,
        };
        let text = self.grid.text_between(TerminalPoint::default(), end);
        text.trim_end().to_owned()
    }

    pub fn selected_text(&self, anchor: TerminalPoint, head: TerminalPoint) -> String {
        let (start, end) = if anchor <= head {
            (anchor, head)
        } else {
            (head, anchor)
        };
        self.grid.text_between(start, end)
    }
}

impl Default for TerminalScreen {
    fn default() -> Self {
        Self::new(grid::DEFAULT_COLUMNS)
    }
}

#[cfg(test)]
mod tests;
