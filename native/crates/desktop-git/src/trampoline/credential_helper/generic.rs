use url::Url;

use super::{CredentialHelperHandler, HelperRequest};
use crate::trampoline::{
    accounts::GitAccount, credential::Credential, endpoint::url_without_credentials,
    error::TrampolineError,
};

impl CredentialHelperHandler {
    pub(super) async fn generic_credential(
        &self,
        request: &HelperRequest<'_>,
        url: &Url,
    ) -> Result<Option<Credential>, TrampolineError> {
        if let Some(helper) = self.enabled_external_helper() {
            let credential = helper.fill(request.credential, request.context).await?;
            log::info!("credential-helper: found credential in external helper");
            return Ok(Some(credential));
        }
        if let Some(account) = self.find_generic_account(url).await? {
            log::info!(
                "credential-helper: found generic credential for {}",
                account.endpoint
            );
            return Ok(Some(request.credential.with_account(&account)));
        }
        if request.context.is_background_task {
            log::debug!("credential-helper: background task environment, skipping prompt");
            return Ok(None);
        }
        let username = Some(url.username()).filter(|username| !username.is_empty());
        let prompter = &self.stores.prompter;
        let account = prompter
            .generic_git_authentication(url.as_str(), username)
            .await;
        log::info!(
            "credential-helper: prompt for {}: {}",
            url_without_credentials(url),
            if account.is_some() {
                "completed"
            } else {
                "cancelled"
            }
        );
        Ok(account.map(|account| request.credential.with_account(&account)))
    }

    async fn find_generic_account(&self, url: &Url) -> Result<Option<GitAccount>, TrampolineError> {
        let credentials = &self.stores.credentials;
        let endpoint = url_without_credentials(url);
        let login = if url.username().is_empty() {
            credentials.generic_username(&endpoint).await
        } else {
            Some(url.username().to_owned())
        };
        let Some(login) = login.filter(|login| !login.is_empty()) else {
            return Ok(None);
        };
        let password = credentials.generic_password(&endpoint, &login).await?;
        let Some(token) = password.filter(|password| !password.is_empty()) else {
            log::warn!("credential: generic password for {endpoint} missing");
            return Ok(None);
        };
        Ok(Some(GitAccount {
            login,
            endpoint,
            token,
        }))
    }
}
