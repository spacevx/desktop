use vte::{Params, Perform};

use super::{TerminalLine, TerminalPoint, TerminalRun, sgr, style::TerminalStyle};

pub(super) const DEFAULT_COLUMNS: usize = 80;
pub(super) const SCROLLBACK_LINES: usize = 1000;
const TAB_WIDTH: usize = 8;
const LINE_FEED: u8 = b'\n';
const VERTICAL_TAB: u8 = 0x0b;
const FORM_FEED: u8 = 0x0c;
const CARRIAGE_RETURN: u8 = b'\r';
const BACKSPACE: u8 = 0x08;
const TAB: u8 = b'\t';

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Cell {
    character: char,
    style: TerminalStyle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Continuation {
    Start,
    Wrapped,
}

#[derive(Clone, Debug)]
struct Row {
    cells: Vec<Cell>,
    continuation: Continuation,
}

impl Row {
    const fn new(continuation: Continuation) -> Self {
        Self {
            cells: Vec::new(),
            continuation,
        }
    }

    fn to_line(&self) -> TerminalLine {
        let mut runs: Vec<TerminalRun> = Vec::new();
        for cell in &self.cells {
            match runs.last_mut() {
                Some(run) if run.style == cell.style => run.text.push(cell.character),
                Some(_) | None => runs.push(TerminalRun {
                    text: cell.character.to_string(),
                    style: cell.style,
                }),
            }
        }
        TerminalLine { runs }
    }

    fn text(&self, from: usize, to: usize) -> String {
        let count = to.saturating_sub(from);
        let text: String = self
            .cells
            .iter()
            .skip(from)
            .take(count)
            .map(|cell| cell.character)
            .collect();
        text.trim_end().to_owned()
    }
}

pub(super) struct Grid {
    columns: usize,
    rows: Vec<Row>,
    column: usize,
    style: TerminalStyle,
    dirty_from: usize,
}

impl Grid {
    pub(super) fn new(columns: usize) -> Self {
        Self {
            columns: columns.max(1),
            rows: vec![Row::new(Continuation::Start)],
            column: 0,
            style: TerminalStyle::default(),
            dirty_from: 0,
        }
    }

    pub(super) const fn columns(&self) -> usize {
        self.columns
    }

    fn last_index(&self) -> usize {
        self.rows.len().saturating_sub(1)
    }

    fn mark_dirty(&mut self) {
        self.dirty_from = self.dirty_from.min(self.last_index());
    }

    pub(super) fn take_dirty_from(&mut self) -> usize {
        let dirty = self.dirty_from;
        self.dirty_from = self.rows.len();
        dirty
    }

    pub(super) fn trim_scrollback(&mut self) -> usize {
        let excess = self.rows.len().saturating_sub(SCROLLBACK_LINES);
        if excess > 0 {
            self.rows.drain(..excess);
            self.dirty_from = self.dirty_from.saturating_sub(excess);
        }
        excess
    }

    pub(super) fn lines_from(&self, index: usize) -> impl Iterator<Item = TerminalLine> + '_ {
        self.rows.iter().skip(index).map(Row::to_line)
    }

    pub(super) fn text_between(&self, start: TerminalPoint, end: TerminalPoint) -> String {
        let mut text = String::new();
        let count = end.line.saturating_sub(start.line).saturating_add(1);
        for (index, row) in self.rows.iter().enumerate().skip(start.line).take(count) {
            if index > start.line && row.continuation == Continuation::Start {
                text.push('\n');
            }
            let from = if index == start.line { start.column } else { 0 };
            let to = if index == end.line {
                end.column
            } else {
                usize::MAX
            };
            text.push_str(&row.text(from, to));
        }
        text
    }

    fn push_row(&mut self, continuation: Continuation) {
        self.rows.push(Row::new(continuation));
        self.column = 0;
        self.mark_dirty();
    }

    fn blank(&self) -> Cell {
        Cell {
            character: ' ',
            style: self.style.blank(),
        }
    }

    fn write(&mut self, character: char) {
        if self.column >= self.columns {
            self.push_row(Continuation::Wrapped);
        }
        let cell = Cell {
            character,
            style: self.style,
        };
        let blank = self.blank();
        let column = self.column;
        if let Some(row) = self.rows.last_mut() {
            if row.cells.len() < column {
                row.cells.resize(column, blank);
            }
            match row.cells.get_mut(column) {
                Some(existing) => *existing = cell,
                None => row.cells.push(cell),
            }
        }
        self.column = column.saturating_add(1);
        self.mark_dirty();
    }

    fn tab(&mut self) {
        let next = (self.column / TAB_WIDTH + 1) * TAB_WIDTH;
        self.column = next.min(self.columns.saturating_sub(1));
    }

    fn backspace(&mut self) {
        self.column = self
            .column
            .min(self.columns.saturating_sub(1))
            .saturating_sub(1);
    }

    fn erase_in_line(&mut self, mode: u16) {
        let blank = self.blank();
        let column = self.column.min(self.columns);
        let columns = self.columns;
        let has_background = blank.style != TerminalStyle::default();
        let Some(row) = self.rows.last_mut() else {
            return;
        };
        match mode {
            0 => {
                row.cells.truncate(column);
                if has_background {
                    row.cells.resize(columns, blank);
                }
            }
            1 => {
                let end = column.saturating_add(1).min(columns);
                if row.cells.len() < end {
                    row.cells.resize(end, blank);
                }
                row.cells
                    .iter_mut()
                    .take(end)
                    .for_each(|cell| *cell = blank);
            }
            2 => {
                row.cells.clear();
                if has_background {
                    row.cells.resize(columns, blank);
                }
            }
            _ => return,
        }
        self.mark_dirty();
    }
}

impl Perform for Grid {
    fn print(&mut self, character: char) {
        self.write(character);
    }

    fn execute(&mut self, byte: u8) {
        match byte {
            LINE_FEED | VERTICAL_TAB | FORM_FEED => self.push_row(Continuation::Start),
            CARRIAGE_RETURN => self.column = 0,
            BACKSPACE => self.backspace(),
            TAB => self.tab(),
            _ => {}
        }
    }

    fn csi_dispatch(
        &mut self,
        parameters: &Params,
        intermediates: &[u8],
        is_ignored: bool,
        action: char,
    ) {
        if is_ignored || !intermediates.is_empty() {
            return;
        }
        match action {
            'm' => sgr::apply(&mut self.style, parameters),
            'K' => {
                let mode = parameters
                    .iter()
                    .next()
                    .and_then(|parameter| parameter.first().copied())
                    .unwrap_or(0);
                self.erase_in_line(mode);
            }
            _ => {}
        }
    }
}
