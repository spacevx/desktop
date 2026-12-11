use desktop_github::{
    Account, DOT_COM_API_ENDPOINT, OAuthApplication, OAuthCallback, OAuthState, enterprise_api_url,
    is_dot_com_address, validate_enterprise_url,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuthenticationStep {
    pub endpoint: String,
    pub expected_login: Option<String>,
    pub error: Option<String>,
    pub is_loading: bool,
    pub oauth_state: Option<OAuthState>,
}

impl AuthenticationStep {
    const fn new(endpoint: String, expected_login: Option<String>) -> Self {
        Self {
            endpoint,
            expected_login,
            error: None,
            is_loading: false,
            oauth_state: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SignInState {
    EndpointEntry { error: Option<String> },
    Authentication(AuthenticationStep),
    Success,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CodeExchange {
    pub endpoint: String,
    pub code: String,
    pub expected_login: Option<String>,
    pub state: OAuthState,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CallbackOutcome {
    Ignored,
    Failed,
    Exchange(CodeExchange),
}

#[derive(Debug, Default)]
pub struct SignInFlow {
    state: Option<SignInState>,
    resolving: Option<OAuthState>,
}

impl SignInFlow {
    pub const fn state(&self) -> Option<&SignInState> {
        self.state.as_ref()
    }

    pub fn reset(&mut self) {
        self.state = None;
        self.resolving = None;
    }

    pub fn begin_dot_com(&mut self) {
        self.begin_for_endpoint(DOT_COM_API_ENDPOINT.to_owned(), None);
    }

    pub fn begin_for_endpoint(&mut self, endpoint: String, expected_login: Option<String>) {
        self.reset();
        self.state = Some(SignInState::Authentication(AuthenticationStep::new(
            endpoint,
            expected_login,
        )));
    }

    pub fn begin_enterprise(&mut self) {
        self.reset();
        self.state = Some(SignInState::EndpointEntry { error: None });
    }

    pub fn set_endpoint(&mut self, address: &str) {
        if !matches!(self.state, Some(SignInState::EndpointEntry { .. })) {
            return;
        }
        if is_dot_com_address(address) {
            self.begin_dot_com();
            return;
        }
        let endpoint = validate_enterprise_url(address)
            .map_err(|error| error.to_string())
            .and_then(|url| enterprise_api_url(&url).map_err(|error| error.to_string()));
        self.state = Some(match endpoint {
            Ok(endpoint) => SignInState::Authentication(AuthenticationStep::new(endpoint, None)),
            Err(error) => SignInState::EndpointEntry { error: Some(error) },
        });
    }

    fn authentication_mut(&mut self) -> Option<&mut AuthenticationStep> {
        match self.state.as_mut()? {
            SignInState::Authentication(step) => Some(step),
            SignInState::EndpointEntry { .. } | SignInState::Success => None,
        }
    }

    pub fn start_browser_authentication(
        &mut self,
        application: &OAuthApplication,
        oauth_state: OAuthState,
    ) -> Option<String> {
        let step = self.authentication_mut()?;
        match application.authorization_url(
            &step.endpoint,
            &oauth_state,
            step.expected_login.as_deref(),
        ) {
            Ok(url) => {
                step.error = None;
                step.is_loading = true;
                step.oauth_state = Some(oauth_state);
                Some(url)
            }
            Err(error) => {
                step.error = Some(error.to_string());
                None
            }
        }
    }

    fn active_step(&mut self, state: &OAuthState) -> Option<&mut AuthenticationStep> {
        self.authentication_mut()
            .filter(|step| step.oauth_state.as_ref() == Some(state))
    }

    pub fn callback(&mut self, callback: &OAuthCallback) -> CallbackOutcome {
        let state = callback.state().clone();
        let is_resolving = self.resolving.as_ref() == Some(&state);
        let Some(step) = self.active_step(&state) else {
            log::warn!(
                "requestAuthenticatedUser was not called with valid OAuth state. This is likely due to a browser reloading the callback URL. Contact GitHub Support if you believe this is an error"
            );
            return CallbackOutcome::Ignored;
        };
        match callback {
            OAuthCallback::Failed {
                error, description, ..
            } => {
                step.error = Some(description.clone().unwrap_or_else(|| error.clone()));
                step.is_loading = false;
                CallbackOutcome::Failed
            }
            OAuthCallback::Authorized { .. } if is_resolving => CallbackOutcome::Ignored,
            OAuthCallback::Authorized { code, .. } => {
                let exchange = CodeExchange {
                    endpoint: step.endpoint.clone(),
                    code: code.clone(),
                    expected_login: step.expected_login.clone(),
                    state: state.clone(),
                };
                self.resolving = Some(state);
                CallbackOutcome::Exchange(exchange)
            }
        }
    }

    pub fn finish(
        &mut self,
        state: &OAuthState,
        result: Result<Account, String>,
    ) -> Option<Account> {
        if self.resolving.as_ref() == Some(state) {
            self.resolving = None;
        }
        let step = self.active_step(state)?;
        match result {
            Ok(account) => {
                self.state = Some(SignInState::Success);
                Some(account)
            }
            Err(error) => {
                step.error = Some(error);
                step.is_loading = false;
                None
            }
        }
    }
}

#[cfg(test)]
mod tests;
