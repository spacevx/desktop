use super::{DiffRow, DiffRowKind};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SplitRow {
    pub before: Option<usize>,
    pub after: Option<usize>,
}

impl SplitRow {
    const fn both(index: usize) -> Self {
        Self {
            before: Some(index),
            after: Some(index),
        }
    }

    const fn before(index: usize) -> Self {
        Self {
            before: Some(index),
            after: None,
        }
    }

    const fn after(index: usize) -> Self {
        Self {
            before: None,
            after: Some(index),
        }
    }
}

fn group_start(row: &DiffRow) -> Option<usize> {
    row.group.map(|group| group.first_line)
}

fn push_group(deleted: &[usize], added: &[usize], split: &mut Vec<SplitRow>) {
    let paired = deleted.len().min(added.len());
    split.extend(deleted.iter().zip(added).map(|(before, after)| SplitRow {
        before: Some(*before),
        after: Some(*after),
    }));
    split.extend(deleted.iter().skip(paired).copied().map(SplitRow::before));
    split.extend(added.iter().skip(paired).copied().map(SplitRow::after));
}

pub fn split_diff_rows(rows: &[DiffRow]) -> Vec<SplitRow> {
    let mut split = Vec::with_capacity(rows.len());
    let mut index = 0;
    while let Some(row) = rows.get(index) {
        match (row.kind, group_start(row)) {
            (DiffRowKind::Hunk | DiffRowKind::Deleted, None) | (DiffRowKind::Hunk, Some(_)) => {
                split.push(SplitRow::before(index));
            }
            (DiffRowKind::Context, _) => split.push(SplitRow::both(index)),
            (DiffRowKind::Added, None) => split.push(SplitRow::after(index)),
            (DiffRowKind::Added | DiffRowKind::Deleted, Some(start)) => {
                let end = rows
                    .iter()
                    .skip(index)
                    .position(|candidate| group_start(candidate) != Some(start))
                    .map_or(rows.len(), |length| index + length);
                let (deleted, added): (Vec<usize>, Vec<usize>) =
                    (index..end).partition(|position| {
                        rows.get(*position)
                            .is_some_and(|row| row.kind == DiffRowKind::Deleted)
                    });
                push_group(&deleted, &added, &mut split);
                index = end;
                continue;
            }
        }
        index += 1;
    }
    split
}
