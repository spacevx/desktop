use crate::{BranchName, Commit, CommitSha, FORKED_REMOTE_PREFIX, RemoteName};

const REMOTE_REF_PREFIX: &str = "refs/remotes/";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BranchKind {
    Local,
    Remote,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct AheadBehind {
    pub ahead: u32,
    pub behind: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompareResult {
    pub ahead_behind: AheadBehind,
    pub commits: Vec<Commit>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TrackingBranch {
    pub reference: String,
    pub sha: CommitSha,
    pub upstream_reference: String,
    pub upstream_sha: CommitSha,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StartPoint {
    CurrentBranch,
    DefaultBranch,
    Head,
    UpstreamDefaultBranch,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Branch {
    pub name: BranchName,
    pub upstream: Option<BranchName>,
    pub tip: CommitSha,
    pub kind: BranchKind,
    pub reference: String,
}

pub fn without_remote_prefix(name: &str) -> Option<&str> {
    name.split_once('/').map(|(_, rest)| rest)
}

impl Branch {
    pub fn upstream_remote_name(&self) -> Option<RemoteName> {
        let (remote, _) = self.upstream.as_ref()?.as_str().split_once('/')?;
        RemoteName::new(remote).ok()
    }

    pub fn remote_name(&self) -> Option<RemoteName> {
        match self.kind {
            BranchKind::Local => None,
            BranchKind::Remote => {
                let (remote, _) = self
                    .reference
                    .strip_prefix(REMOTE_REF_PREFIX)?
                    .split_once('/')?;
                RemoteName::new(remote).ok()
            }
        }
    }

    pub fn upstream_without_remote(&self) -> Option<&str> {
        without_remote_prefix(self.upstream.as_ref()?.as_str())
    }

    pub fn name_without_remote(&self) -> &str {
        match self.kind {
            BranchKind::Local => self.name.as_str(),
            BranchKind::Remote => without_remote_prefix(self.name.as_str())
                .filter(|name| !name.is_empty())
                .unwrap_or(self.name.as_str()),
        }
    }

    pub fn is_desktop_fork_remote_branch(&self) -> bool {
        self.kind == BranchKind::Remote && self.name.as_str().starts_with(FORKED_REMOTE_PREFIX)
    }
}

#[cfg(test)]
mod tests {
    use super::{Branch, BranchKind};
    use crate::{BranchName, CommitSha};

    fn branch(name: &str, upstream: Option<&str>, kind: BranchKind, reference: &str) -> Branch {
        Branch {
            name: BranchName::new(name).unwrap(),
            upstream: upstream.map(|upstream| BranchName::new(upstream).unwrap()),
            tip: CommitSha::new("7cd6640e5b6ca8dbfd0b33d0281ebe702127079c").unwrap(),
            kind,
            reference: reference.to_owned(),
        }
    }

    #[test]
    fn reads_the_upstream_of_a_local_branch() {
        let local = branch(
            "feature",
            Some("origin/team/feature"),
            BranchKind::Local,
            "refs/heads/feature",
        );
        assert_eq!(local.upstream_remote_name().unwrap().as_str(), "origin");
        assert_eq!(local.upstream_without_remote(), Some("team/feature"));
        assert_eq!(local.remote_name(), None);
        assert_eq!(local.name_without_remote(), "feature");
    }

    #[test]
    fn reads_the_remote_of_a_remote_branch() {
        let remote = branch(
            "github-desktop-fork/main",
            None,
            BranchKind::Remote,
            "refs/remotes/github-desktop-fork/main",
        );
        assert_eq!(
            remote.remote_name().unwrap().as_str(),
            "github-desktop-fork"
        );
        assert_eq!(remote.name_without_remote(), "main");
        assert!(remote.is_desktop_fork_remote_branch());
    }
}
