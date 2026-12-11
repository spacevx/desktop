use thiserror::Error;

#[derive(Clone, Debug, Error, PartialEq, Eq)]
pub enum ModelError {
    #[error("`{0}` is not a commit SHA")]
    InvalidCommitSha(String),
    #[error("`{0}` is not a valid branch name")]
    InvalidBranchName(String),
    #[error("`{0}` is not a valid remote name")]
    InvalidRemoteName(String),
    #[error("the repository path `{0}` is not absolute")]
    RelativeRepositoryPath(String),
    #[error("could not parse the identity `{0}`")]
    InvalidIdentity(String),
}
