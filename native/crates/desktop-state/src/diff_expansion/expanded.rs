use std::sync::Arc;

use desktop_models::{DiffHunkExpansionType, TextDiff};

use super::{
    DiffFileContents, ExpansionDirection, expand_text_diff_hunk, expand_whole_text_diff,
    text_diff_with_bottom_dummy_hunk,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiffExpansion {
    new_lines: Arc<[String]>,
    current: Arc<TextDiff>,
    collapsed: Option<Arc<TextDiff>>,
}

pub fn expansion_request(
    hunk_index: usize,
    expansion: DiffHunkExpansionType,
) -> Option<(usize, ExpansionDirection)> {
    match expansion {
        DiffHunkExpansionType::Down => hunk_index
            .checked_sub(1)
            .map(|index| (index, ExpansionDirection::Down)),
        DiffHunkExpansionType::Up | DiffHunkExpansionType::Short => {
            Some((hunk_index, ExpansionDirection::Up))
        }
        DiffHunkExpansionType::None | DiffHunkExpansionType::Both => None,
    }
}

impl DiffExpansion {
    pub fn new(diff: &TextDiff, contents: &DiffFileContents) -> Option<Self> {
        if !contents.can_be_expanded || contents.new_lines.is_empty() {
            return None;
        }
        let current = text_diff_with_bottom_dummy_hunk(
            diff,
            contents.old_lines.len(),
            contents.new_lines.len(),
        )
        .unwrap_or_else(|| diff.clone());
        Some(Self {
            new_lines: contents.new_lines.clone().into(),
            current: Arc::new(current),
            collapsed: None,
        })
    }

    pub fn text(&self) -> &TextDiff {
        &self.current
    }

    pub const fn is_whole_file_expanded(&self) -> bool {
        self.collapsed.is_some()
    }

    pub fn can_expand_whole_file(&self) -> bool {
        !matches!(
            self.current.hunks.as_slice(),
            [only] if only.expansion_type == DiffHunkExpansionType::None
        )
    }

    fn with_text(&self, current: TextDiff, collapsed: Option<Arc<TextDiff>>) -> Self {
        Self {
            new_lines: Arc::clone(&self.new_lines),
            current: Arc::new(current),
            collapsed,
        }
    }

    pub fn expand_hunk(&self, hunk_index: usize, expansion: DiffHunkExpansionType) -> Option<Self> {
        let (index, direction) = expansion_request(hunk_index, expansion)?;
        let expanded = expand_text_diff_hunk(&self.current, index, direction, &self.new_lines)?;
        Some(self.with_text(expanded, self.collapsed.clone()))
    }

    pub fn expand_whole_file(&self) -> Option<Self> {
        let expanded = expand_whole_text_diff(&self.current, &self.new_lines)?;
        Some(self.with_text(expanded, Some(Arc::clone(&self.current))))
    }

    pub fn collapse(&self) -> Option<Self> {
        let collapsed = self.collapsed.as_ref()?;
        Some(Self {
            new_lines: Arc::clone(&self.new_lines),
            current: Arc::clone(collapsed),
            collapsed: None,
        })
    }
}
