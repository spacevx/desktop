use desktop_kit::{
    icons::{IconSymbol, octicons},
    tokens::Tokens,
};
use desktop_models::{AppFileStatus, AppFileStatusDetail, ConflictedFileStatus};
use gpui_kit::Rgba;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StatusBadge {
    New,
    Modified,
    Deleted,
    Renamed,
    Copied,
    Conflicted,
    Resolved,
}

impl StatusBadge {
    pub(crate) const fn of(status: &AppFileStatus) -> Self {
        match &status.detail {
            AppFileStatusDetail::New | AppFileStatusDetail::Untracked => Self::New,
            AppFileStatusDetail::Modified => Self::Modified,
            AppFileStatusDetail::Deleted => Self::Deleted,
            AppFileStatusDetail::Renamed { .. } => Self::Renamed,
            AppFileStatusDetail::Copied { .. } => Self::Copied,
            AppFileStatusDetail::Conflicted(ConflictedFileStatus::WithMarkers {
                conflict_marker_count: 0,
                ..
            }) => Self::Resolved,
            AppFileStatusDetail::Conflicted(
                ConflictedFileStatus::WithMarkers { .. } | ConflictedFileStatus::Manual { .. },
            ) => Self::Conflicted,
        }
    }

    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::New => "New",
            Self::Modified => "Modified",
            Self::Deleted => "Deleted",
            Self::Renamed => "Renamed",
            Self::Copied => "Copied",
            Self::Conflicted => "Conflicted",
            Self::Resolved => "Resolved",
        }
    }

    pub(crate) const fn icon(self) -> IconSymbol {
        match self {
            Self::New | Self::Copied => octicons::DIFF_ADDED,
            Self::Modified => octicons::DIFF_MODIFIED,
            Self::Deleted => octicons::DIFF_REMOVED,
            Self::Renamed => octicons::DIFF_RENAMED,
            Self::Conflicted => octicons::ALERT,
            Self::Resolved => octicons::CHECK,
        }
    }

    pub(crate) const fn color(self, tokens: &Tokens) -> Rgba {
        match self {
            Self::New | Self::Copied | Self::Resolved => tokens.color_new,
            Self::Modified => tokens.color_modified,
            Self::Deleted => tokens.color_deleted,
            Self::Renamed => tokens.color_renamed,
            Self::Conflicted => tokens.color_conflicted,
        }
    }
}

#[cfg(test)]
mod tests {
    use desktop_models::{
        AppFileStatus, AppFileStatusDetail, ConflictedFileStatus, UnmergedEntry,
        UnmergedEntrySummary,
    };

    use super::StatusBadge;

    fn badge(detail: AppFileStatusDetail) -> StatusBadge {
        StatusBadge::of(&AppFileStatus::new(detail))
    }

    fn conflict(conflict_marker_count: usize) -> AppFileStatusDetail {
        AppFileStatusDetail::Conflicted(ConflictedFileStatus::WithMarkers {
            entry: unmerged(),
            conflict_marker_count,
        })
    }

    const fn unmerged() -> UnmergedEntry {
        UnmergedEntry::new(UnmergedEntrySummary::BothModified, None)
    }

    #[test]
    fn untracked_files_read_as_new() {
        assert_eq!(badge(AppFileStatusDetail::Untracked), StatusBadge::New);
        assert_eq!(badge(AppFileStatusDetail::New).label(), "New");
    }

    #[test]
    fn renames_and_copies_keep_their_own_label() {
        let renamed = AppFileStatusDetail::Renamed {
            old_path: "old.txt".to_owned(),
            includes_modifications: false,
        };
        let copied = AppFileStatusDetail::Copied {
            old_path: "old.txt".to_owned(),
            includes_modifications: false,
        };
        assert_eq!(badge(renamed).label(), "Renamed");
        assert_eq!(badge(copied).label(), "Copied");
    }

    #[test]
    fn a_conflict_without_markers_left_is_resolved() {
        assert_eq!(badge(conflict(0)), StatusBadge::Resolved);
        assert_eq!(badge(conflict(3)), StatusBadge::Conflicted);
        let manual =
            AppFileStatusDetail::Conflicted(ConflictedFileStatus::Manual { entry: unmerged() });
        assert_eq!(badge(manual), StatusBadge::Conflicted);
    }
}
