use std::sync::Arc;

use desktop_models::{Commit, CommitSha};

use super::{ReorderPlan, SquashMessageRequest, last_retained_commit_ref};
use crate::HistoryState;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InsertionSide {
    Above,
    Below,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CommitDropTarget {
    Insertion { row: usize, side: InsertionSide },
    Commit { row: usize },
    Branch { name: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReorderDrop {
    pub before_row: Option<usize>,
    pub last_retained_commit_ref: Option<String>,
}

pub const fn insertion_row(row: usize, side: InsertionSide) -> usize {
    match side {
        InsertionSide::Above => row,
        InsertionSide::Below => row.saturating_add(1),
    }
}

fn rows_of(commits: &[Arc<Commit>], commit_shas: &[CommitSha]) -> Vec<usize> {
    let mut rows: Vec<usize> = commits
        .iter()
        .filter_map(|commit| commit_shas.iter().position(|sha| *sha == commit.sha))
        .collect();
    rows.sort_unstable();
    rows
}

fn is_contiguous(sorted: &[usize]) -> bool {
    sorted
        .windows(2)
        .all(|pair| matches!(pair, [lower, upper] if lower.checked_add(1) == Some(*upper)))
}

fn is_dropped_in_place(sorted: &[usize], base_row: Option<usize>) -> bool {
    if !is_contiguous(sorted) {
        return false;
    }
    let Some(first) = sorted.first().copied() else {
        return false;
    };
    let is_right_above = match base_row {
        None => first == 0,
        Some(base) => base.checked_add(1) == Some(first),
    };
    let is_within = base_row.is_some_and(|base| sorted.contains(&base));
    is_right_above || is_within
}

pub fn reorder_drop(
    insertion: usize,
    commits: &[Arc<Commit>],
    commit_shas: &[CommitSha],
    has_more: bool,
) -> Option<ReorderDrop> {
    let base_row = insertion.checked_sub(1);
    if commit_shas.is_empty() || base_row.is_some_and(|base| base > commit_shas.len()) {
        return None;
    }
    let rows = rows_of(commits, commit_shas);
    if is_dropped_in_place(&rows, base_row) {
        return None;
    }
    let mut involved = rows;
    involved.extend(base_row);
    Some(ReorderDrop {
        before_row: base_row,
        last_retained_commit_ref: last_retained_commit_ref(&involved, commit_shas, has_more),
    })
}

pub fn squash_drop(
    target_row: usize,
    commits: &[Arc<Commit>],
    commit_shas: &[CommitSha],
    has_more: bool,
) -> Option<Option<String>> {
    let target = commit_shas.get(target_row)?;
    if !commits.iter().any(|commit| commit.sha != *target) {
        return None;
    }
    let mut rows = rows_of(commits, commit_shas);
    rows.push(target_row);
    Some(last_retained_commit_ref(&rows, commit_shas, has_more))
}

pub fn auto_scroll_delta(
    distance_from_top: f32,
    distance_from_bottom: f32,
    edge: f32,
    speed: f32,
) -> Option<f32> {
    let intensity = |distance: f32| speed * edge / distance;
    if distance_from_bottom > 0.0 && distance_from_bottom < edge {
        return Some(intensity(distance_from_bottom));
    }
    if distance_from_top > 0.0 && distance_from_top < edge {
        return Some(-intensity(distance_from_top));
    }
    None
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyboardMotion {
    Up,
    Down,
    Home,
    End,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyboardInsertion {
    pub commits: Vec<Arc<Commit>>,
    pub rows: Vec<usize>,
    pub insertion: usize,
}

impl KeyboardInsertion {
    pub fn new(commits: Vec<Arc<Commit>>, commit_shas: &[CommitSha], selected: &[usize]) -> Self {
        let rows = rows_of(&commits, commit_shas);
        Self {
            commits,
            rows,
            insertion: selected.first().copied().unwrap_or_default(),
        }
    }

    pub fn move_insertion(&mut self, motion: KeyboardMotion, row_count: usize) -> bool {
        let insertion = match motion {
            KeyboardMotion::Up => self.insertion.saturating_sub(1),
            KeyboardMotion::Down => self.insertion.saturating_add(1).min(row_count),
            KeyboardMotion::Home => 0,
            KeyboardMotion::End => row_count,
        };
        let is_changed = insertion != self.insertion;
        self.insertion = insertion;
        is_changed
    }

    pub const fn side_for(&self, row: usize) -> Option<InsertionSide> {
        if self.insertion == row {
            Some(InsertionSide::Above)
        } else if self.insertion == row.saturating_add(1) {
            Some(InsertionSide::Below)
        } else {
            None
        }
    }

    pub fn is_selected(&self, row: usize) -> bool {
        self.rows.contains(&row)
    }

    pub fn announcement(&self, row_count: usize) -> String {
        let plural = if self.commits.len() == 1 { "" } else { "s" };
        let point = if self.insertion < row_count {
            format!("before commit {}", self.insertion.saturating_add(1))
        } else {
            format!("after commit {}", self.insertion)
        };
        format!("Press Enter to insert the selected commit{plural} {point} or Escape to cancel.")
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DraggedCommits {
    pub commits: Vec<Arc<Commit>>,
}

impl DraggedCommits {
    pub fn of(history: &HistoryState, row: usize) -> Option<Self> {
        let grabbed = history.commit_at(row)?;
        let selected = history.selected_commits();
        let commits = if selected.iter().any(|commit| commit.sha == grabbed.sha) {
            let mut ordered: Vec<Arc<Commit>> = selected;
            ordered.sort_by_key(|commit| history.row_of(&commit.sha));
            ordered
        } else {
            vec![Arc::clone(grabbed)]
        };
        Some(Self { commits })
    }

    pub fn first(&self) -> Option<&Arc<Commit>> {
        self.commits.first()
    }

    pub fn reorder_plan(&self, insertion: usize, history: &HistoryState) -> Option<ReorderPlan> {
        let drop = reorder_drop(
            insertion,
            &self.commits,
            history.commit_shas(),
            history.has_more(),
        )?;
        let before_commit = match drop.before_row {
            Some(row) => Some(Arc::clone(history.commit_at(row)?)),
            None => None,
        };
        Some(ReorderPlan {
            to_move: self.commits.clone(),
            before_commit,
            last_retained_commit_ref: drop.last_retained_commit_ref,
        })
    }

    pub fn squash_request(
        &self,
        target_row: usize,
        history: &HistoryState,
    ) -> Option<SquashMessageRequest> {
        let reference = squash_drop(
            target_row,
            &self.commits,
            history.commit_shas(),
            history.has_more(),
        )?;
        let onto = Arc::clone(history.commit_at(target_row)?);
        Some(SquashMessageRequest::new(&self.commits, onto, reference))
    }

    pub fn can_squash_onto(&self, target: &CommitSha) -> bool {
        self.commits.iter().all(|commit| commit.sha != *target)
    }
}
