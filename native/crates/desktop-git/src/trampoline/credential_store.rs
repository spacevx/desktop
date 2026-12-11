use crate::BoxFuture;

use super::{accounts::GitAccount, error::TrampolineError};

pub trait CredentialStore: Send + Sync {
    fn generic_username<'a>(&'a self, endpoint: &'a str) -> BoxFuture<'a, Option<String>>;

    fn generic_password<'a>(
        &'a self,
        endpoint: &'a str,
        login: &'a str,
    ) -> BoxFuture<'a, Result<Option<String>, TrampolineError>>;

    fn store_generic_credential<'a>(
        &'a self,
        credential: &'a GitAccount,
    ) -> BoxFuture<'a, Result<(), TrampolineError>>;

    fn delete_generic_credential<'a>(
        &'a self,
        endpoint: &'a str,
        login: &'a str,
    ) -> BoxFuture<'a, Result<(), TrampolineError>>;
}
