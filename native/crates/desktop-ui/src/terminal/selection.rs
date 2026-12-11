use desktop_state::TerminalPoint;
use gpui_kit::Pixels;

const HALF: f32 = 0.5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct CellMetrics {
    pub(super) width: Pixels,
    pub(super) height: Pixels,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Selection {
    pub(super) anchor: TerminalPoint,
    pub(super) head: TerminalPoint,
}

impl Selection {
    pub(super) const fn at(point: TerminalPoint) -> Self {
        Self {
            anchor: point,
            head: point,
        }
    }

    pub(super) fn is_empty(&self) -> bool {
        self.anchor == self.head
    }

    fn ordered(&self) -> (TerminalPoint, TerminalPoint) {
        if self.anchor <= self.head {
            (self.anchor, self.head)
        } else {
            (self.head, self.anchor)
        }
    }

    pub(super) fn columns_on(&self, line: usize, columns: usize) -> Option<(usize, usize)> {
        let (start, end) = self.ordered();
        if line < start.line || line > end.line {
            return None;
        }
        let from = if line == start.line { start.column } else { 0 };
        let to = if line == end.line {
            end.column.min(columns)
        } else {
            columns
        };
        (to > from).then_some((from, to))
    }
}

pub(super) fn point_at(
    x: Pixels,
    y: Pixels,
    metrics: CellMetrics,
    line_count: usize,
    columns: usize,
) -> TerminalPoint {
    let last_line = line_count.saturating_sub(1);
    let line = (0..last_line)
        .take_while(|index| metrics.height * (index + 1) <= y)
        .count();
    let column = (0..columns)
        .take_while(|index| metrics.width * *index + metrics.width * HALF <= x)
        .count();
    TerminalPoint { line, column }
}

#[cfg(test)]
mod tests {
    use desktop_state::TerminalPoint;
    use gpui_kit::px;

    use super::{CellMetrics, Selection, point_at};

    const METRICS: CellMetrics = CellMetrics {
        width: px(10.0),
        height: px(20.0),
    };

    #[test]
    fn maps_positions_to_cells() {
        assert_eq!(
            point_at(px(0.0), px(0.0), METRICS, 5, 80),
            TerminalPoint { line: 0, column: 0 }
        );
        assert_eq!(
            point_at(px(26.0), px(45.0), METRICS, 5, 80),
            TerminalPoint { line: 2, column: 3 }
        );
        assert_eq!(
            point_at(px(5000.0), px(5000.0), METRICS, 5, 80),
            TerminalPoint {
                line: 4,
                column: 80
            }
        );
    }

    #[test]
    fn spans_whole_middle_lines() {
        let selection = Selection {
            anchor: TerminalPoint { line: 3, column: 2 },
            head: TerminalPoint { line: 1, column: 5 },
        };
        assert_eq!(selection.columns_on(0, 80), None);
        assert_eq!(selection.columns_on(1, 80), Some((5, 80)));
        assert_eq!(selection.columns_on(2, 80), Some((0, 80)));
        assert_eq!(selection.columns_on(3, 80), Some((0, 2)));
        assert_eq!(selection.columns_on(4, 80), None);
        assert!(Selection::at(TerminalPoint::default()).is_empty());
    }
}
