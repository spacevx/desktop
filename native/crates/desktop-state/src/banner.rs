use std::time::Duration;

use crate::{CherryPickBanner, MultiCommitOperationKind, RewriteBanner};

const SUCCESS_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Banner {
    SuccessfulMerge {
        our_branch: String,
        their_branch: Option<String>,
    },
    MergeConflictsFound {
        our_branch: String,
    },
    BranchAlreadyUpToDate {
        our_branch: String,
        their_branch: Option<String>,
    },
    ConflictsFound(OperationDescription),
    CherryPick(CherryPickBanner),
    SuccessfulRebase {
        target_branch: String,
        base_branch: Option<String>,
    },
    CommitsRewritten(RewriteBanner),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BannerKind {
    SuccessfulMerge,
    MergeConflictsFound,
    BranchAlreadyUpToDate,
    ConflictsFound,
    CherryPick,
    SuccessfulRebase,
    CommitsRewritten,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OperationDescription {
    pub operation: MultiCommitOperationKind,
    pub prefix: &'static str,
    pub branch: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BannerDismissal {
    Dismissable { timeout: Option<Duration> },
    OnlyByAction,
}

impl Banner {
    pub const fn kind(&self) -> BannerKind {
        match self {
            Self::SuccessfulMerge { .. } => BannerKind::SuccessfulMerge,
            Self::MergeConflictsFound { .. } => BannerKind::MergeConflictsFound,
            Self::BranchAlreadyUpToDate { .. } => BannerKind::BranchAlreadyUpToDate,
            Self::ConflictsFound(_) => BannerKind::ConflictsFound,
            Self::CherryPick(_) => BannerKind::CherryPick,
            Self::SuccessfulRebase { .. } => BannerKind::SuccessfulRebase,
            Self::CommitsRewritten(_) => BannerKind::CommitsRewritten,
        }
    }

    pub const fn dismissal(&self) -> BannerDismissal {
        match self {
            Self::SuccessfulMerge { .. }
            | Self::BranchAlreadyUpToDate { .. }
            | Self::SuccessfulRebase { .. } => BannerDismissal::Dismissable {
                timeout: Some(SUCCESS_TIMEOUT),
            },
            Self::MergeConflictsFound { .. } | Self::ConflictsFound(_) => {
                BannerDismissal::OnlyByAction
            }
            Self::CherryPick(banner) => banner.dismissal(),
            Self::CommitsRewritten(banner) => banner.dismissal(),
        }
    }

    pub const fn is_conflicts_banner(&self) -> bool {
        matches!(
            self.kind(),
            BannerKind::ConflictsFound | BannerKind::MergeConflictsFound
        )
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{Banner, BannerDismissal, BannerKind, OperationDescription};
    use crate::MultiCommitOperationKind;

    #[test]
    fn dismisses_success_banners_after_five_seconds() {
        let banner = Banner::SuccessfulMerge {
            our_branch: "main".to_owned(),
            their_branch: None,
        };
        assert_eq!(banner.kind(), BannerKind::SuccessfulMerge);
        assert_eq!(
            banner.dismissal(),
            BannerDismissal::Dismissable {
                timeout: Some(Duration::from_secs(5))
            }
        );
        assert!(!banner.is_conflicts_banner());
    }

    #[test]
    fn keeps_conflicts_banners_until_acted_upon() {
        let banner = Banner::ConflictsFound(OperationDescription {
            operation: MultiCommitOperationKind::Merge,
            prefix: "merge into",
            branch: Some("main".to_owned()),
        });
        assert_eq!(banner.dismissal(), BannerDismissal::OnlyByAction);
        assert!(banner.is_conflicts_banner());
        let merge = Banner::MergeConflictsFound {
            our_branch: "main".to_owned(),
        };
        assert!(merge.is_conflicts_banner());
    }
}
