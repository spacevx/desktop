use desktop_models::DiffSelection;

use crate::{DiffRow, DiffRowKind};

const CONFIRMATION_SUFFIX: &str = "…";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DiffRangeType {
    Additions,
    Deletions,
    Mixed,
}

impl DiffRangeType {
    const fn of_kind(kind: DiffRowKind) -> Option<Self> {
        match kind {
            DiffRowKind::Added => Some(Self::Additions),
            DiffRowKind::Deleted => Some(Self::Deletions),
            DiffRowKind::Hunk | DiffRowKind::Context => None,
        }
    }

    const fn combined(self, other: Self) -> Self {
        match (self, other) {
            (Self::Additions, Self::Additions) => Self::Additions,
            (Self::Deletions, Self::Deletions) => Self::Deletions,
            (
                Self::Additions | Self::Deletions | Self::Mixed,
                Self::Additions | Self::Deletions | Self::Mixed,
            ) => Self::Mixed,
        }
    }

    const fn adjective(self) -> &'static str {
        match self {
            Self::Additions => "added",
            Self::Deletions => "removed",
            Self::Mixed => "modified",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct LineDrag {
    anchor: usize,
    current: usize,
    is_selecting: bool,
}

impl LineDrag {
    pub const fn start(line: usize, is_line_selected: bool) -> Self {
        Self {
            anchor: line,
            current: line,
            is_selecting: !is_line_selected,
        }
    }

    #[must_use]
    pub const fn extended_to(self, line: usize) -> Self {
        Self {
            current: line,
            ..self
        }
    }

    const fn first(&self) -> usize {
        if self.anchor < self.current {
            self.anchor
        } else {
            self.current
        }
    }

    const fn last(&self) -> usize {
        if self.anchor > self.current {
            self.anchor
        } else {
            self.current
        }
    }

    pub const fn contains(&self, line: usize) -> bool {
        line >= self.first() && line <= self.last()
    }

    pub fn applied_to(&self, selection: &DiffSelection) -> DiffSelection {
        let length = self.last() - self.first() + 1;
        selection.with_range_selection(self.first(), length, self.is_selecting)
    }
}

pub fn is_line_shown_selected(
    line: usize,
    selection: &DiffSelection,
    drag: Option<&LineDrag>,
) -> bool {
    let is_stored = selection.is_selected(line);
    match drag {
        Some(drag) if drag.contains(line) => drag.is_selecting,
        Some(_) | None => is_stored,
    }
}

pub fn group_range_type(rows: &[DiffRow], first_line: usize) -> Option<DiffRangeType> {
    rows.iter()
        .filter(|row| {
            row.group
                .is_some_and(|group| group.first_line == first_line)
        })
        .filter_map(|row| DiffRangeType::of_kind(row.kind))
        .reduce(DiffRangeType::combined)
}

pub fn discard_label(range_type: DiffRangeType, line_count: usize) -> String {
    let plural = if line_count > 1 { "s" } else { "" };
    format!(
        "Discard {} line{plural}{CONFIRMATION_SUFFIX}",
        range_type.adjective()
    )
}

#[cfg(test)]
mod tests;
