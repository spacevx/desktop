use crate::{ModelError, RemoteName};

pub const FORKED_REMOTE_PREFIX: &str = "github-desktop-";

pub fn fork_pull_request_remote_name(remote: &str) -> Result<RemoteName, ModelError> {
    RemoteName::new(&format!("{FORKED_REMOTE_PREFIX}{remote}"))
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Remote {
    pub name: RemoteName,
    pub url: String,
}
