use desktop_models::{AheadBehind, BranchName, Remote, RemoteName};

use crate::Tip;

const GROUP_SIZE: usize = 3;
const GROUP_SEPARATOR: char = ',';

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RemoteSuggestion {
    PublishBranch {
        branch: BranchName,
    },
    Pull {
        branch: BranchName,
        remote: RemoteName,
        behind: u32,
    },
    Push {
        remote: RemoteName,
        ahead: u32,
    },
}

impl RemoteSuggestion {
    pub fn of(
        tip: &Tip,
        remote: Option<&Remote>,
        ahead_behind: Option<AheadBehind>,
    ) -> Option<Self> {
        let branch = tip.branch()?.name.clone();
        let remote = remote?.name.clone();
        let Some(ahead_behind) = ahead_behind else {
            return Some(Self::PublishBranch { branch });
        };
        if ahead_behind.behind > 0 {
            Some(Self::Pull {
                branch,
                remote,
                behind: ahead_behind.behind,
            })
        } else if ahead_behind.ahead > 0 {
            Some(Self::Push {
                remote,
                ahead: ahead_behind.ahead,
            })
        } else {
            None
        }
    }
}

pub fn format_count(count: u32) -> String {
    let digits = count.to_string();
    let mut formatted = String::with_capacity(digits.len() + digits.len() / GROUP_SIZE);
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(GROUP_SIZE) {
            formatted.push(GROUP_SEPARATOR);
        }
        formatted.push(digit);
    }
    formatted
}

#[cfg(test)]
mod tests {
    use desktop_models::{
        AheadBehind, Branch, BranchKind, BranchName, CommitSha, Remote, RemoteName,
    };

    use super::{RemoteSuggestion, format_count};
    use crate::Tip;

    const SHA: &str = "0123456789abcdef0123456789abcdef01234567";

    fn tip() -> Tip {
        Tip::Valid(Branch {
            name: BranchName::new("main").unwrap(),
            upstream: None,
            tip: CommitSha::new(SHA).unwrap(),
            kind: BranchKind::Local,
            reference: "refs/heads/main".to_owned(),
        })
    }

    fn origin() -> Remote {
        Remote {
            name: RemoteName::new("origin").unwrap(),
            url: "https://example.com/desktop.git".to_owned(),
        }
    }

    fn suggestion(ahead: u32, behind: u32) -> Option<RemoteSuggestion> {
        RemoteSuggestion::of(&tip(), Some(&origin()), Some(AheadBehind { ahead, behind }))
    }

    #[test]
    fn suggests_nothing_without_a_branch_or_a_remote() {
        let ahead = Some(AheadBehind {
            ahead: 1,
            behind: 0,
        });
        assert_eq!(
            RemoteSuggestion::of(&Tip::Unknown, Some(&origin()), ahead),
            None
        );
        assert_eq!(RemoteSuggestion::of(&tip(), None, ahead), None);
    }

    #[test]
    fn suggests_publishing_a_branch_without_upstream() {
        assert_eq!(
            RemoteSuggestion::of(&tip(), Some(&origin()), None),
            Some(RemoteSuggestion::PublishBranch {
                branch: BranchName::new("main").unwrap()
            })
        );
    }

    #[test]
    fn suggests_pulling_before_pushing() {
        let remote = RemoteName::new("origin").unwrap();
        assert_eq!(
            suggestion(2, 3),
            Some(RemoteSuggestion::Pull {
                branch: BranchName::new("main").unwrap(),
                remote: remote.clone(),
                behind: 3
            })
        );
        assert_eq!(
            suggestion(2, 0),
            Some(RemoteSuggestion::Push { remote, ahead: 2 })
        );
        assert_eq!(suggestion(0, 0), None);
    }

    #[test]
    fn groups_thousands() {
        assert_eq!(format_count(0), "0");
        assert_eq!(format_count(999), "999");
        assert_eq!(format_count(1000), "1,000");
        assert_eq!(format_count(1_234_567), "1,234,567");
    }
}
