use std::sync::Arc;

use desktop_models::{AccountIdentity, Repository};
use url::Url;

use crate::BoxFuture;

use super::{
    accounts::{AccountStore, GitAccount, LeaseError, LeasedAccount, is_same_account},
    command::{TrampolineCommand, TrampolineCommandHandler},
    credential::{Credential, PASSWORD_KEY, USERNAME_KEY},
    credential_store::CredentialStore,
    endpoint::{api_endpoint, is_same_origin, url_without_credentials},
    endpoint_kind::{EndpointKind, endpoint_kind},
    error::TrampolineError,
    external::ExternalCredentialHelper,
    prompter::Prompter,
    tokens::{TokenContext, TrampolineTokens},
};

mod generic;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CredentialOutcome {
    AssignedAccount,
    AfterPrompt,
    UnavailableInBackground,
    NotProvided,
    Rejected,
}

pub type CredentialOutcomeListener = Arc<dyn Fn(CredentialOutcome) + Send + Sync>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CredentialOperation {
    Get,
    Store,
    Erase,
}

impl CredentialOperation {
    fn parse(value: &str) -> Option<Self> {
        [Self::Get, Self::Store, Self::Erase]
            .into_iter()
            .find(|operation| operation.as_str() == value)
    }

    const fn as_str(self) -> &'static str {
        match self {
            Self::Get => "get",
            Self::Store => "store",
            Self::Erase => "erase",
        }
    }
}

#[derive(Clone)]
pub struct CredentialHelperStores {
    pub accounts: Arc<dyn AccountStore>,
    pub credentials: Arc<dyn CredentialStore>,
    pub prompter: Arc<dyn Prompter>,
}

pub struct CredentialHelperHandler {
    tokens: TrampolineTokens,
    stores: CredentialHelperStores,
    external_helper: Option<ExternalCredentialHelper>,
    outcome_listener: Option<CredentialOutcomeListener>,
}

struct HelperRequest<'a> {
    credential: &'a Credential,
    token: &'a str,
    context: &'a TokenContext,
}

impl CredentialHelperHandler {
    pub fn new(tokens: TrampolineTokens, stores: CredentialHelperStores) -> Self {
        Self {
            tokens,
            stores,
            external_helper: None,
            outcome_listener: None,
        }
    }

    #[must_use]
    pub fn with_external_helper(mut self, helper: ExternalCredentialHelper) -> Self {
        self.external_helper = Some(helper);
        self
    }

    #[must_use]
    pub fn with_outcome_listener(mut self, listener: CredentialOutcomeListener) -> Self {
        self.outcome_listener = Some(listener);
        self
    }

    fn report(&self, outcome: CredentialOutcome) {
        if let Some(listener) = &self.outcome_listener {
            listener(outcome);
        }
    }

    fn enabled_external_helper(&self) -> Option<&ExternalCredentialHelper> {
        self.external_helper
            .as_ref()
            .filter(|helper| helper.is_enabled())
    }

    async fn kind(&self, credential: &Credential, url: &Url) -> EndpointKind {
        endpoint_kind(credential, url, self.stores.accounts.as_ref()).await
    }

    async fn run(
        &self,
        operation: CredentialOperation,
        request: &HelperRequest<'_>,
    ) -> Result<Option<String>, TrampolineError> {
        match operation {
            CredentialOperation::Get => self.get_formatted(request).await,
            CredentialOperation::Store => self.store(request).await.map(|()| None),
            CredentialOperation::Erase => self.erase(request).await.map(|()| None),
        }
    }

    async fn get_formatted(
        &self,
        request: &HelperRequest<'_>,
    ) -> Result<Option<String>, TrampolineError> {
        let url = request.credential.url()?;
        if let Some(credential) = self.get(request, &url).await? {
            return credential.format().map(Some);
        }
        log::info!(
            "credential-helper: could not find credential for {}",
            url_without_credentials(&url)
        );
        self.tokens
            .reject_credentials_for_endpoint(request.token, url.as_str());
        Ok(None)
    }

    async fn get(
        &self,
        request: &HelperRequest<'_>,
        url: &Url,
    ) -> Result<Option<Credential>, TrampolineError> {
        let mut kind = None;
        let repository = self.repository_for(request, url, &mut kind).await;
        let repository_endpoint = repository
            .as_ref()
            .and_then(|repository| repository.github_repository.as_ref())
            .map(|github_repository| github_repository.endpoint().to_owned());
        if let (Some(repository), Some(endpoint)) = (&repository, &repository_endpoint)
            && is_same_origin(url, endpoint)
        {
            return self
                .repository_credential(request, repository, endpoint)
                .await;
        }
        if let Some(fallback) = &request.context.fallback_account
            && is_same_origin(url, &fallback.endpoint)
        {
            return self.fallback_credential(request, fallback).await;
        }
        let kind = match kind {
            Some(kind) => kind,
            None => self.kind(request.credential, url).await,
        };
        if kind != EndpointKind::Generic {
            log::info!(
                "credential-helper: no matching account for {}",
                url_without_credentials(url)
            );
            return Ok(None);
        }
        self.generic_credential(request, url).await
    }

    async fn repository_for(
        &self,
        request: &HelperRequest<'_>,
        url: &Url,
        kind: &mut Option<EndpointKind>,
    ) -> Option<Repository> {
        let path = &request.context.path;
        let repository = self.stores.accounts.repository_at(path).await?;
        if repository.github_repository.is_some() {
            return Some(repository);
        }
        let resolved = self.kind(request.credential, url).await;
        *kind = Some(resolved);
        let endpoint = api_endpoint(url).filter(|_| resolved != EndpointKind::Generic);
        let Some(endpoint) = endpoint else {
            return Some(repository);
        };
        let prompter = &self.stores.prompter;
        Some(
            prompter
                .associate_repository_with_endpoint(repository, &endpoint)
                .await,
        )
    }

    async fn repository_credential(
        &self,
        request: &HelperRequest<'_>,
        repository: &Repository,
        endpoint: &str,
    ) -> Result<Option<Credential>, TrampolineError> {
        let is_background_task = request.context.is_background_task;
        let failure = if is_background_task {
            CredentialOutcome::UnavailableInBackground
        } else {
            CredentialOutcome::NotProvided
        };
        let signed_in = self.stores.accounts.accounts().await;
        let assigned = repository.account_identity().and_then(|identity| {
            signed_in
                .into_iter()
                .find(|account| is_same_account(account, &identity))
        });
        let is_assigned = assigned.is_some();
        let account = match assigned {
            Some(account) => Some(account),
            None if is_background_task => None,
            None => self.stores.prompter.repository_account(repository).await,
        };
        let credential = match account.filter(|account| account.endpoint == endpoint) {
            Some(account) => self
                .leased_credential(request, &account)
                .await
                .inspect_err(|_| self.report(failure))?,
            None => None,
        };
        self.report(match (&credential, is_assigned) {
            (None, _) => failure,
            (Some(_), true) => CredentialOutcome::AssignedAccount,
            (Some(_), false) => CredentialOutcome::AfterPrompt,
        });
        Ok(credential)
    }

    async fn fallback_credential(
        &self,
        request: &HelperRequest<'_>,
        fallback: &AccountIdentity,
    ) -> Result<Option<Credential>, TrampolineError> {
        let signed_in = self.stores.accounts.accounts().await;
        let account = signed_in
            .iter()
            .find(|account| is_same_account(account, fallback));
        match account {
            Some(account) => self.leased_credential(request, account).await,
            None => Ok(None),
        }
    }

    async fn leased_credential(
        &self,
        request: &HelperRequest<'_>,
        account: &AccountIdentity,
    ) -> Result<Option<Credential>, TrampolineError> {
        let leased = self
            .stores
            .accounts
            .lease_account_token(account, request.token)
            .await;
        match leased {
            Ok(LeasedAccount { account, lease }) => {
                self.tokens.hold_credential_lease(request.token, lease);
                Ok(Some(request.credential.with_account(&account)))
            }
            Err(LeaseError::RequiresSignIn) => {
                log::info!("credential-helper: GitHub credential requires sign in");
                Ok(None)
            }
            Err(LeaseError::Unavailable(reason)) => Err(TrampolineError::Store(reason)),
        }
    }

    async fn store(&self, request: &HelperRequest<'_>) -> Result<(), TrampolineError> {
        let url = request.credential.url()?;
        if self.kind(request.credential, &url).await != EndpointKind::Generic {
            return Ok(());
        }
        if let Some(helper) = self.enabled_external_helper() {
            return helper.approve(request.credential, request.context).await;
        }
        let account = GitAccount {
            endpoint: url_without_credentials(&url),
            login: required(request.credential, USERNAME_KEY)?,
            token: required(request.credential, PASSWORD_KEY)?,
        };
        let credentials = &self.stores.credentials;
        credentials.store_generic_credential(&account).await
    }

    async fn erase(&self, request: &HelperRequest<'_>) -> Result<(), TrampolineError> {
        let url = request.credential.url()?;
        if self.kind(request.credential, &url).await != EndpointKind::Generic {
            self.report(CredentialOutcome::Rejected);
            return Ok(());
        }
        if let Some(helper) = self.enabled_external_helper() {
            return helper.reject(request.credential, request.context).await;
        }
        let endpoint = url_without_credentials(&url);
        let login = required(request.credential, USERNAME_KEY)?;
        let credentials = &self.stores.credentials;
        credentials
            .delete_generic_credential(&endpoint, &login)
            .await
    }
}

fn required(credential: &Credential, key: &str) -> Result<String, TrampolineError> {
    credential
        .get(key)
        .map(str::to_owned)
        .ok_or_else(|| TrampolineError::Credential(format!("credential missing {key}")))
}

impl TrampolineCommandHandler for CredentialHelperHandler {
    fn handle<'a>(&'a self, command: &'a TrampolineCommand) -> BoxFuture<'a, Option<String>> {
        Box::pin(async move {
            let operation = CredentialOperation::parse(command.parameters.first()?)?;
            let context = self.tokens.context(&command.token)?;
            let credential = Credential::parse(&command.stdin);
            let request = HelperRequest {
                credential: &credential,
                token: &command.token,
                context: &context,
            };
            match self.run(operation, &request).await {
                Ok(output) => output,
                Err(error) => {
                    log::error!("credential-helper: {} failed: {error}", operation.as_str());
                    None
                }
            }
        })
    }
}

#[cfg(test)]
mod tests;
