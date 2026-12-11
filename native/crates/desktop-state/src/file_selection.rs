#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectionGesture {
    Replace,
    Toggle,
    Extend,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectionDirection {
    Up,
    Down,
}

fn rows_between(origin: usize, row: usize) -> Vec<usize> {
    if row >= origin {
        (origin..=row).collect()
    } else {
        (row..=origin).rev().collect()
    }
}

pub fn selection_after_click(
    selected: &[usize],
    row: usize,
    gesture: SelectionGesture,
) -> Vec<usize> {
    match (gesture, selected.first()) {
        (SelectionGesture::Extend, Some(origin)) => rows_between(*origin, row),
        (SelectionGesture::Toggle, Some(_)) => toggled(selected, row),
        (SelectionGesture::Replace, _)
        | (SelectionGesture::Extend | SelectionGesture::Toggle, None) => vec![row],
    }
}

fn toggled(selected: &[usize], row: usize) -> Vec<usize> {
    if !selected.contains(&row) {
        return selected.iter().copied().chain([row]).collect();
    }
    if selected.len() == 1 {
        return selected.to_vec();
    }
    selected
        .iter()
        .copied()
        .filter(|selected_row| *selected_row != row)
        .collect()
}

pub fn selection_after_extension(
    selected: &[usize],
    direction: SelectionDirection,
    row_count: usize,
) -> Option<Vec<usize>> {
    let last_row = row_count.checked_sub(1)?;
    let (Some(origin), Some(active)) = (selected.first(), selected.last()) else {
        return Some(vec![match direction {
            SelectionDirection::Up => last_row,
            SelectionDirection::Down => 0,
        }]);
    };
    let next = match direction {
        SelectionDirection::Up => active.checked_sub(1)?,
        SelectionDirection::Down => active.checked_add(1).filter(|row| *row <= last_row)?,
    };
    Some(rows_between(*origin, next))
}

#[cfg(test)]
mod tests {
    use super::{
        SelectionDirection, SelectionGesture, selection_after_click, selection_after_extension,
    };

    #[test]
    fn a_plain_click_selects_one_row() {
        let selection = selection_after_click(&[1, 2, 3], 5, SelectionGesture::Replace);
        assert_eq!(selection, [5]);
    }

    #[test]
    fn a_toggle_click_adds_and_removes_rows() {
        let added = selection_after_click(&[1], 4, SelectionGesture::Toggle);
        assert_eq!(added, [1, 4]);
        let removed = selection_after_click(&added, 1, SelectionGesture::Toggle);
        assert_eq!(removed, [4]);
    }

    #[test]
    fn a_toggle_click_keeps_the_last_selected_row() {
        let selection = selection_after_click(&[4], 4, SelectionGesture::Toggle);
        assert_eq!(selection, [4]);
    }

    #[test]
    fn an_extending_click_selects_from_the_first_selected_row() {
        let down = selection_after_click(&[2, 7], 5, SelectionGesture::Extend);
        assert_eq!(down, [2, 3, 4, 5]);
        let up = selection_after_click(&[4], 1, SelectionGesture::Extend);
        assert_eq!(up, [4, 3, 2, 1]);
        let same = selection_after_click(&[4], 4, SelectionGesture::Extend);
        assert_eq!(same, [4]);
    }

    #[test]
    fn a_modified_click_without_selection_selects_the_row() {
        assert_eq!(selection_after_click(&[], 3, SelectionGesture::Extend), [3]);
        assert_eq!(selection_after_click(&[], 3, SelectionGesture::Toggle), [3]);
    }

    #[test]
    fn the_keyboard_extends_from_the_origin_to_the_next_row() {
        let down = selection_after_extension(&[2], SelectionDirection::Down, 5);
        assert_eq!(down, Some(vec![2, 3]));
        let back = selection_after_extension(&[2, 3], SelectionDirection::Up, 5);
        assert_eq!(back, Some(vec![2]));
        let above = selection_after_extension(&[2], SelectionDirection::Up, 5);
        assert_eq!(above, Some(vec![2, 1]));
    }

    #[test]
    fn the_keyboard_stops_at_the_ends() {
        assert_eq!(
            selection_after_extension(&[0], SelectionDirection::Up, 5),
            None
        );
        assert_eq!(
            selection_after_extension(&[3, 4], SelectionDirection::Down, 5),
            None
        );
        assert_eq!(
            selection_after_extension(&[], SelectionDirection::Down, 0),
            None
        );
    }

    #[test]
    fn the_keyboard_starts_a_selection_when_there_is_none() {
        let down = selection_after_extension(&[], SelectionDirection::Down, 5);
        assert_eq!(down, Some(vec![0]));
        let up = selection_after_extension(&[], SelectionDirection::Up, 5);
        assert_eq!(up, Some(vec![4]));
    }
}
