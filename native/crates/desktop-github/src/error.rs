use thiserror::Error;

use crate::{EnterpriseUrlError, HttpError, OAuthTokenError, UnreadableCredential};

#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum GitHubError {
    #[error("the address is not a valid URL")]
    InvalidUrl,
    #[error("the server returned a response that cannot be read")]
    InvalidResponse,
    #[error("the server answered with HTTP status {0}")]
    Status(u16),
    #[error(transparent)]
    Http(#[from] HttpError),
    #[error(transparent)]
    OAuth(#[from] OAuthTokenError),
    #[error(transparent)]
    EnterpriseUrl(#[from] EnterpriseUrlError),
    #[error(transparent)]
    Credential(#[from] UnreadableCredential),
}
