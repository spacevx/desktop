#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Motion {
    Previous,
    Next,
    First,
    Last,
    PageUp,
    PageDown,
}

impl Motion {
    pub(crate) fn for_key(key: &str) -> Option<Self> {
        match key {
            "up" => Some(Self::Previous),
            "down" => Some(Self::Next),
            "home" => Some(Self::First),
            "end" => Some(Self::Last),
            "pageup" => Some(Self::PageUp),
            "pagedown" => Some(Self::PageDown),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Extent {
    pub(crate) row_count: usize,
    pub(crate) page_size: usize,
}

fn forward(start: usize, row_count: usize, can_select: &dyn Fn(usize) -> bool) -> Option<usize> {
    (start..row_count).find(|&row| can_select(row))
}

fn backward(start: usize, can_select: &dyn Fn(usize) -> bool) -> Option<usize> {
    (0..=start).rev().find(|&row| can_select(row))
}

pub(crate) fn destination(
    motion: Motion,
    current: Option<usize>,
    extent: Extent,
    can_select: &dyn Fn(usize) -> bool,
) -> Option<usize> {
    let Extent {
        row_count,
        page_size,
    } = extent;
    let last = row_count.checked_sub(1)?;
    let first_row = || forward(0, row_count, can_select);
    let last_row = || backward(last, can_select);
    match (motion, current) {
        (Motion::First | Motion::Next | Motion::PageDown, None) | (Motion::First, Some(_)) => {
            first_row()
        }
        (Motion::Last | Motion::Previous | Motion::PageUp, None) | (Motion::Last, Some(_)) => {
            last_row()
        }
        (Motion::Next, Some(row)) => {
            forward(row.saturating_add(1), row_count, can_select).or_else(first_row)
        }
        (Motion::Previous, Some(row)) => row
            .checked_sub(1)
            .and_then(|start| backward(start, can_select))
            .or_else(last_row),
        (Motion::PageDown, Some(row)) => {
            let target = row.saturating_add(page_size.max(1)).min(last);
            forward(target, row_count, can_select).or_else(|| backward(target, can_select))
        }
        (Motion::PageUp, Some(row)) => {
            let target = row.saturating_sub(page_size.max(1));
            backward(target, can_select).or_else(|| forward(target, row_count, can_select))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Extent, Motion, destination};

    const EXTENT: Extent = Extent {
        row_count: 6,
        page_size: 3,
    };

    fn every_row(_: usize) -> bool {
        true
    }

    fn skips_headers(row: usize) -> bool {
        row != 0 && row != 3
    }

    #[test]
    fn maps_keys_to_motions() {
        assert_eq!(Motion::for_key("down"), Some(Motion::Next));
        assert_eq!(Motion::for_key("pageup"), Some(Motion::PageUp));
        assert_eq!(Motion::for_key("a"), None);
    }

    #[test]
    fn wraps_around_the_ends() {
        assert_eq!(
            destination(Motion::Next, Some(5), EXTENT, &every_row),
            Some(0)
        );
        assert_eq!(
            destination(Motion::Previous, Some(0), EXTENT, &every_row),
            Some(5)
        );
    }

    #[test]
    fn skips_rows_that_cannot_be_selected() {
        assert_eq!(
            destination(Motion::Next, Some(2), EXTENT, &skips_headers),
            Some(4)
        );
        assert_eq!(
            destination(Motion::Previous, Some(4), EXTENT, &skips_headers),
            Some(2)
        );
        assert_eq!(
            destination(Motion::First, Some(4), EXTENT, &skips_headers),
            Some(1)
        );
        assert_eq!(
            destination(Motion::Next, Some(5), EXTENT, &skips_headers),
            Some(1)
        );
    }

    #[test]
    fn pages_clamp_to_the_list() {
        assert_eq!(
            destination(Motion::PageDown, Some(1), EXTENT, &every_row),
            Some(4)
        );
        assert_eq!(
            destination(Motion::PageDown, Some(4), EXTENT, &every_row),
            Some(5)
        );
        assert_eq!(
            destination(Motion::PageUp, Some(1), EXTENT, &every_row),
            Some(0)
        );
        assert_eq!(
            destination(Motion::PageUp, Some(4), EXTENT, &skips_headers),
            Some(1)
        );
    }

    #[test]
    fn starts_from_an_end_without_a_selection() {
        assert_eq!(
            destination(Motion::Next, None, EXTENT, &skips_headers),
            Some(1)
        );
        assert_eq!(
            destination(Motion::Previous, None, EXTENT, &every_row),
            Some(5)
        );
    }

    #[test]
    fn an_empty_list_has_no_destination() {
        let empty = Extent {
            row_count: 0,
            page_size: 3,
        };
        assert_eq!(destination(Motion::Next, None, empty, &every_row), None);
    }
}
