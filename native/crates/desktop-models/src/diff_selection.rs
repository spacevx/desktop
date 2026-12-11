use std::{collections::BTreeSet, sync::Arc};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DiffSelectionType {
    All,
    Partial,
    None,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum InitialSelection {
    All,
    None,
}

impl InitialSelection {
    const fn inverted(self) -> Self {
        match self {
            Self::All => Self::None,
            Self::None => Self::All,
        }
    }

    const fn matches(self, is_selected: bool) -> bool {
        match self {
            Self::All => is_selected,
            Self::None => !is_selected,
        }
    }
}

impl From<InitialSelection> for DiffSelectionType {
    fn from(selection: InitialSelection) -> Self {
        match selection {
            InitialSelection::All => Self::All,
            InitialSelection::None => Self::None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct DiffSelection {
    default_selection: InitialSelection,
    diverging_lines: Option<BTreeSet<usize>>,
    selectable_lines: Option<Arc<BTreeSet<usize>>>,
}

impl DiffSelection {
    pub const fn from_initial_selection(initial_selection: InitialSelection) -> Self {
        Self {
            default_selection: initial_selection,
            diverging_lines: None,
            selectable_lines: None,
        }
    }

    fn resolved_selection(&self) -> Option<InitialSelection> {
        let Some(diverging) = self
            .diverging_lines
            .as_ref()
            .filter(|lines| !lines.is_empty())
        else {
            return Some(self.default_selection);
        };
        let is_inverted = self
            .selectable_lines
            .as_ref()
            .is_some_and(|selectable| selectable.as_ref() == diverging);
        is_inverted.then(|| self.default_selection.inverted())
    }

    pub fn selection_type(&self) -> DiffSelectionType {
        self.resolved_selection()
            .map_or(DiffSelectionType::Partial, DiffSelectionType::from)
    }

    pub fn is_selected(&self, line_index: usize) -> bool {
        let is_divergent = self
            .diverging_lines
            .as_ref()
            .is_some_and(|lines| lines.contains(&line_index));
        match self.default_selection {
            InitialSelection::All => !is_divergent,
            InitialSelection::None => is_divergent,
        }
    }

    pub fn is_range_selected(&self, from: usize, length: usize) -> DiffSelectionType {
        if length == 0 {
            return DiffSelectionType::None;
        }
        if let Some(selection) = self.resolved_selection() {
            return selection.into();
        }
        let mut lines = (from..from.saturating_add(length)).map(|line| self.is_selected(line));
        let is_first_selected = lines.next().unwrap_or(false);
        if lines.any(|is_selected| is_selected != is_first_selected) {
            DiffSelectionType::Partial
        } else if is_first_selected {
            DiffSelectionType::All
        } else {
            DiffSelectionType::None
        }
    }

    pub fn is_selectable(&self, line_index: usize) -> bool {
        self.selectable_lines
            .as_ref()
            .is_none_or(|lines| lines.contains(&line_index))
    }

    #[must_use]
    pub fn with_line_selection(&self, line_index: usize, is_selected: bool) -> Self {
        self.with_range_selection(line_index, 1, is_selected)
    }

    #[must_use]
    pub fn with_range_selection(&self, from: usize, length: usize, is_selected: bool) -> Self {
        let range = from..from.saturating_add(length);
        let selectable = |line: &usize| self.is_selectable(*line);
        match self.resolved_selection() {
            Some(selection) if selection.matches(is_selected) => self.clone(),
            Some(selection) => Self {
                default_selection: selection,
                diverging_lines: Some(range.filter(selectable).collect()),
                selectable_lines: self.selectable_lines.clone(),
            },
            None => {
                let mut diverging = self.diverging_lines.clone().unwrap_or_default();
                if self.default_selection.matches(is_selected) {
                    diverging.retain(|line| !range.contains(line));
                } else {
                    diverging.extend(range.filter(selectable));
                }
                Self {
                    default_selection: self.default_selection,
                    diverging_lines: (!diverging.is_empty()).then_some(diverging),
                    selectable_lines: self.selectable_lines.clone(),
                }
            }
        }
    }

    #[must_use]
    pub fn with_toggle_line_selection(&self, line_index: usize) -> Self {
        self.with_line_selection(line_index, !self.is_selected(line_index))
    }

    #[must_use]
    pub fn with_select_all(&self) -> Self {
        self.with_default(InitialSelection::All)
    }

    #[must_use]
    pub fn with_select_none(&self) -> Self {
        self.with_default(InitialSelection::None)
    }

    fn with_default(&self, default_selection: InitialSelection) -> Self {
        Self {
            default_selection,
            diverging_lines: None,
            selectable_lines: self.selectable_lines.clone(),
        }
    }

    #[must_use]
    pub fn with_selectable_lines(&self, selectable_lines: BTreeSet<usize>) -> Self {
        let diverging_lines = self.diverging_lines.as_ref().map(|lines| {
            lines
                .intersection(&selectable_lines)
                .copied()
                .collect::<BTreeSet<_>>()
        });
        Self {
            default_selection: self.default_selection,
            diverging_lines,
            selectable_lines: Some(Arc::new(selectable_lines)),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::{DiffSelection, DiffSelectionType, InitialSelection};

    fn all() -> DiffSelection {
        DiffSelection::from_initial_selection(InitialSelection::All)
    }

    #[test]
    fn starts_with_the_initial_selection() {
        assert_eq!(all().selection_type(), DiffSelectionType::All);
        assert!(all().is_selected(12));
        let none = DiffSelection::from_initial_selection(InitialSelection::None);
        assert_eq!(none.selection_type(), DiffSelectionType::None);
        assert!(!none.is_selected(12));
    }

    #[test]
    fn becomes_partial_when_a_line_diverges() {
        let selection = all().with_line_selection(2, false);
        assert_eq!(selection.selection_type(), DiffSelectionType::Partial);
        assert!(!selection.is_selected(2));
        assert!(selection.is_selected(3));
        assert_eq!(selection.is_range_selected(0, 2), DiffSelectionType::All);
        assert_eq!(selection.is_range_selected(2, 1), DiffSelectionType::None);
        assert_eq!(
            selection.is_range_selected(1, 3),
            DiffSelectionType::Partial
        );
        assert_eq!(selection.is_range_selected(1, 0), DiffSelectionType::None);
        assert_eq!(selection.with_toggle_line_selection(2), all());
    }

    #[test]
    fn inverts_when_every_selectable_line_diverges() {
        let selectable: BTreeSet<usize> = [1, 2, 4].into();
        let selection = all()
            .with_selectable_lines(selectable)
            .with_range_selection(0, 5, false);
        assert_eq!(selection.selection_type(), DiffSelectionType::None);
        assert!(!selection.is_selectable(3));
        let partial = selection.with_line_selection(2, true);
        assert_eq!(partial.selection_type(), DiffSelectionType::Partial);
        assert!(partial.is_selected(2));
        assert!(!partial.is_selected(1));
        assert_eq!(
            partial.with_select_all().selection_type(),
            DiffSelectionType::All
        );
        assert_eq!(
            partial.with_select_none().selection_type(),
            DiffSelectionType::None
        );
    }

    #[test]
    fn drops_diverging_lines_that_are_no_longer_selectable() {
        let selection = all().with_range_selection(1, 3, false);
        let narrowed = selection.with_selectable_lines([3, 7].into());
        assert!(narrowed.is_selected(1));
        assert!(!narrowed.is_selected(3));
        assert!(narrowed.is_selected(7));
    }
}
