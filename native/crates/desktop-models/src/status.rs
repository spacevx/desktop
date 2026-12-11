#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GitStatusEntry {
    Modified,
    Added,
    Deleted,
    Renamed,
    Copied,
    Unchanged,
    Untracked,
    Ignored,
    UpdatedButUnmerged,
}

impl GitStatusEntry {
    pub const fn from_code(code: char) -> Option<Self> {
        match code {
            'M' => Some(Self::Modified),
            'A' => Some(Self::Added),
            'D' => Some(Self::Deleted),
            'R' => Some(Self::Renamed),
            'C' => Some(Self::Copied),
            '.' => Some(Self::Unchanged),
            '?' => Some(Self::Untracked),
            '!' => Some(Self::Ignored),
            'U' => Some(Self::UpdatedButUnmerged),
            _ => None,
        }
    }

    pub const fn code(self) -> char {
        match self {
            Self::Modified => 'M',
            Self::Added => 'A',
            Self::Deleted => 'D',
            Self::Renamed => 'R',
            Self::Copied => 'C',
            Self::Unchanged => '.',
            Self::Untracked => '?',
            Self::Ignored => '!',
            Self::UpdatedButUnmerged => 'U',
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct SubmoduleStatus {
    pub has_commit_changed: bool,
    pub has_modified_changes: bool,
    pub has_untracked_changes: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum UnmergedEntrySummary {
    AddedByUs,
    DeletedByUs,
    AddedByThem,
    DeletedByThem,
    BothDeleted,
    BothAdded,
    BothModified,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct UnmergedEntry {
    pub action: UnmergedEntrySummary,
    pub us: GitStatusEntry,
    pub them: GitStatusEntry,
    pub submodule_status: Option<SubmoduleStatus>,
}

impl UnmergedEntry {
    pub const fn new(
        action: UnmergedEntrySummary,
        submodule_status: Option<SubmoduleStatus>,
    ) -> Self {
        use GitStatusEntry::{Added, Deleted, UpdatedButUnmerged};
        let (us, them) = match action {
            UnmergedEntrySummary::BothAdded => (Added, Added),
            UnmergedEntrySummary::BothModified => (UpdatedButUnmerged, UpdatedButUnmerged),
            UnmergedEntrySummary::AddedByUs => (Added, UpdatedButUnmerged),
            UnmergedEntrySummary::DeletedByThem => (UpdatedButUnmerged, Deleted),
            UnmergedEntrySummary::AddedByThem => (UpdatedButUnmerged, Added),
            UnmergedEntrySummary::DeletedByUs => (Deleted, UpdatedButUnmerged),
            UnmergedEntrySummary::BothDeleted => (Deleted, Deleted),
        };
        Self {
            action,
            us,
            them,
            submodule_status,
        }
    }

    pub const fn is_text_conflict(&self) -> bool {
        matches!(
            self.action,
            UnmergedEntrySummary::BothAdded | UnmergedEntrySummary::BothModified
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OrdinaryChange {
    Added,
    Modified,
    Deleted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct IndexState {
    pub index: Option<GitStatusEntry>,
    pub working_tree: Option<GitStatusEntry>,
    pub submodule_status: Option<SubmoduleStatus>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FileEntry {
    Ordinary {
        change: OrdinaryChange,
        state: IndexState,
    },
    Renamed {
        state: IndexState,
        score: Option<u8>,
    },
    Copied {
        state: IndexState,
        score: Option<u8>,
    },
    Conflicted(UnmergedEntry),
    Untracked {
        submodule_status: Option<SubmoduleStatus>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AppFileStatusKind {
    New,
    Modified,
    Deleted,
    Copied,
    Renamed,
    Conflicted,
    Untracked,
}

impl AppFileStatusKind {
    pub const fn label(self) -> &'static str {
        match self {
            Self::New => "New",
            Self::Modified => "Modified",
            Self::Deleted => "Deleted",
            Self::Copied => "Copied",
            Self::Renamed => "Renamed",
            Self::Conflicted => "Conflicted",
            Self::Untracked => "Untracked",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ConflictedFileStatus {
    WithMarkers {
        entry: UnmergedEntry,
        conflict_marker_count: usize,
    },
    Manual {
        entry: UnmergedEntry,
    },
}

impl ConflictedFileStatus {
    pub const fn entry(&self) -> &UnmergedEntry {
        match self {
            Self::WithMarkers { entry, .. } | Self::Manual { entry } => entry,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum AppFileStatusDetail {
    New,
    Modified,
    Deleted,
    Copied {
        old_path: String,
        includes_modifications: bool,
    },
    Renamed {
        old_path: String,
        includes_modifications: bool,
    },
    Conflicted(ConflictedFileStatus),
    Untracked,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct AppFileStatus {
    pub detail: AppFileStatusDetail,
    pub submodule_status: Option<SubmoduleStatus>,
}

impl AppFileStatus {
    pub const fn new(detail: AppFileStatusDetail) -> Self {
        Self {
            detail,
            submodule_status: None,
        }
    }

    #[must_use]
    pub const fn with_submodule_status(mut self, status: Option<SubmoduleStatus>) -> Self {
        self.submodule_status = status;
        self
    }

    pub const fn kind(&self) -> AppFileStatusKind {
        match &self.detail {
            AppFileStatusDetail::New => AppFileStatusKind::New,
            AppFileStatusDetail::Modified => AppFileStatusKind::Modified,
            AppFileStatusDetail::Deleted => AppFileStatusKind::Deleted,
            AppFileStatusDetail::Copied { .. } => AppFileStatusKind::Copied,
            AppFileStatusDetail::Renamed { .. } => AppFileStatusKind::Renamed,
            AppFileStatusDetail::Conflicted(_) => AppFileStatusKind::Conflicted,
            AppFileStatusDetail::Untracked => AppFileStatusKind::Untracked,
        }
    }

    pub fn old_path(&self) -> Option<&str> {
        match &self.detail {
            AppFileStatusDetail::Copied { old_path, .. }
            | AppFileStatusDetail::Renamed { old_path, .. } => Some(old_path),
            AppFileStatusDetail::New
            | AppFileStatusDetail::Modified
            | AppFileStatusDetail::Deleted
            | AppFileStatusDetail::Conflicted(_)
            | AppFileStatusDetail::Untracked => None,
        }
    }

    pub const fn conflict(&self) -> Option<&ConflictedFileStatus> {
        if let AppFileStatusDetail::Conflicted(conflict) = &self.detail {
            Some(conflict)
        } else {
            None
        }
    }
}
