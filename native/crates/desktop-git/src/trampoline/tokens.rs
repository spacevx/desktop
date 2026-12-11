use std::{
    collections::{HashMap, HashSet},
    fmt,
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use desktop_models::AccountIdentity;
use uuid::Uuid;

use super::{accounts::CredentialLease, ssh_secrets::SshSecretKey};

#[derive(Clone, PartialEq, Eq, Hash)]
pub struct TrampolineToken(Arc<str>);

impl TrampolineToken {
    fn generate() -> Self {
        Self(Arc::from(Uuid::new_v4().to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for TrampolineToken {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("TrampolineToken")
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TokenContext {
    pub path: PathBuf,
    pub is_background_task: bool,
    pub fallback_account: Option<AccountIdentity>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RevokedToken {
    pub context: TokenContext,
    pub has_rejected_credentials: bool,
    pub most_recent_ssh_secret: Option<SshSecretKey>,
}

struct TokenState {
    context: TokenContext,
    rejected_endpoints: HashSet<String>,
    leases: Vec<CredentialLease>,
    most_recent_ssh_secret: Option<SshSecretKey>,
}

#[derive(Clone, Default)]
pub struct TrampolineTokens {
    states: Arc<Mutex<HashMap<Arc<str>, TokenState>>>,
}

impl fmt::Debug for TrampolineTokens {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("TrampolineTokens")
            .field("count", &self.lock().len())
            .finish()
    }
}

impl TrampolineTokens {
    pub fn new() -> Self {
        Self::default()
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<Arc<str>, TokenState>> {
        self.states.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn request(&self, context: TokenContext) -> TrampolineToken {
        let token = TrampolineToken::generate();
        let state = TokenState {
            context,
            rejected_endpoints: HashSet::new(),
            leases: Vec::new(),
            most_recent_ssh_secret: None,
        };
        self.lock().insert(Arc::clone(&token.0), state);
        token
    }

    pub fn revoke(&self, token: &TrampolineToken) -> Option<RevokedToken> {
        let state = self.lock().remove(token.as_str())?;
        let TokenState {
            context,
            rejected_endpoints,
            leases,
            most_recent_ssh_secret,
        } = state;
        drop(leases);
        Some(RevokedToken {
            context,
            has_rejected_credentials: !rejected_endpoints.is_empty(),
            most_recent_ssh_secret,
        })
    }

    pub fn is_valid(&self, token: &str) -> bool {
        self.lock().contains_key(token)
    }

    pub fn context(&self, token: &str) -> Option<TokenContext> {
        self.lock().get(token).map(|state| state.context.clone())
    }

    pub fn reject_credentials_for_endpoint(&self, token: &str, endpoint: &str) {
        if let Some(state) = self.lock().get_mut(token) {
            state.rejected_endpoints.insert(endpoint.to_owned());
        }
    }

    pub fn has_rejected_credentials(&self, token: &str) -> bool {
        self.lock()
            .get(token)
            .is_some_and(|state| !state.rejected_endpoints.is_empty())
    }

    pub fn has_rejected_credentials_for_endpoint(&self, token: &str, endpoint: &str) -> bool {
        self.lock()
            .get(token)
            .is_some_and(|state| state.rejected_endpoints.contains(endpoint))
    }

    pub fn hold_credential_lease(&self, token: &str, lease: CredentialLease) {
        let unheld = {
            let mut states = self.lock();
            match states.get_mut(token) {
                Some(state) => {
                    state.leases.push(lease);
                    None
                }
                None => Some(lease),
            }
        };
        drop(unheld);
    }

    pub fn set_most_recent_ssh_secret(&self, token: &str, key: Option<SshSecretKey>) {
        if let Some(state) = self.lock().get_mut(token) {
            state.most_recent_ssh_secret = key;
        }
    }

    pub fn most_recent_ssh_secret(&self, token: &str) -> Option<SshSecretKey> {
        self.lock()
            .get(token)
            .and_then(|state| state.most_recent_ssh_secret.clone())
    }
}

#[cfg(test)]
mod tests {
    use std::{
        path::PathBuf,
        sync::{
            Arc,
            atomic::{AtomicUsize, Ordering},
        },
    };

    use super::{TokenContext, TrampolineTokens};
    use crate::trampoline::{accounts::CredentialLease, ssh_secrets::SshSecretKey};

    fn context() -> TokenContext {
        TokenContext {
            path: PathBuf::from("C:/repository"),
            is_background_task: false,
            fallback_account: None,
        }
    }

    fn counting_lease(counter: &Arc<AtomicUsize>) -> CredentialLease {
        let counter = Arc::clone(counter);
        CredentialLease::new(move || {
            counter.fetch_add(1, Ordering::SeqCst);
        })
    }

    #[test]
    fn issues_unique_tokens_that_stay_valid_until_revoked() {
        let tokens = TrampolineTokens::new();
        let first = tokens.request(context());
        let second = tokens.request(context());
        assert_ne!(first, second);
        assert_eq!(first.as_str().len(), 36);
        assert!(tokens.is_valid(first.as_str()));
        assert!(tokens.is_valid(second.as_str()));
        assert!(tokens.revoke(&first).is_some());
        assert!(!tokens.is_valid(first.as_str()));
        assert!(tokens.is_valid(second.as_str()));
        assert!(tokens.revoke(&first).is_none());
    }

    #[test]
    fn rejects_tokens_it_did_not_issue() {
        let tokens = TrampolineTokens::new();
        tokens.request(context());
        assert!(!tokens.is_valid(""));
        assert!(!tokens.is_valid("00000000-0000-4000-8000-000000000000"));
        assert_eq!(tokens.context("unknown"), None);
    }

    #[test]
    fn keeps_the_context_of_each_token() {
        let tokens = TrampolineTokens::new();
        let background = TokenContext {
            is_background_task: true,
            ..context()
        };
        let token = tokens.request(background.clone());
        assert_eq!(tokens.context(token.as_str()), Some(background.clone()));
        assert_eq!(tokens.revoke(&token).unwrap().context, background);
    }

    #[test]
    fn remembers_rejected_endpoints_per_token() {
        let tokens = TrampolineTokens::new();
        let token = tokens.request(context());
        let other = tokens.request(context());
        assert!(!tokens.has_rejected_credentials(token.as_str()));
        tokens.reject_credentials_for_endpoint(token.as_str(), "https://example.com/");
        assert!(tokens.has_rejected_credentials(token.as_str()));
        assert!(
            tokens.has_rejected_credentials_for_endpoint(token.as_str(), "https://example.com/")
        );
        assert!(!tokens.has_rejected_credentials_for_endpoint(token.as_str(), "https://b.com/"));
        assert!(!tokens.has_rejected_credentials(other.as_str()));
        assert!(tokens.revoke(&token).unwrap().has_rejected_credentials);
        assert!(!tokens.revoke(&other).unwrap().has_rejected_credentials);
    }

    #[test]
    fn releases_leases_when_the_token_is_revoked() {
        let released = Arc::new(AtomicUsize::new(0));
        let tokens = TrampolineTokens::new();
        let token = tokens.request(context());
        tokens.hold_credential_lease(token.as_str(), counting_lease(&released));
        tokens.hold_credential_lease(token.as_str(), counting_lease(&released));
        assert_eq!(released.load(Ordering::SeqCst), 0);
        tokens.revoke(&token);
        assert_eq!(released.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn releases_a_lease_at_once_for_a_revoked_token() {
        let released = Arc::new(AtomicUsize::new(0));
        let tokens = TrampolineTokens::new();
        let token = tokens.request(context());
        tokens.revoke(&token);
        tokens.hold_credential_lease(token.as_str(), counting_lease(&released));
        assert_eq!(released.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn tracks_the_most_recent_ssh_secret() {
        let tokens = TrampolineTokens::new();
        let token = tokens.request(context());
        let key = SshSecretKey::UserPassword {
            username: "git@example.com".to_owned(),
        };
        tokens.set_most_recent_ssh_secret(token.as_str(), Some(key.clone()));
        assert_eq!(
            tokens.most_recent_ssh_secret(token.as_str()),
            Some(key.clone())
        );
        assert_eq!(
            tokens.revoke(&token).unwrap().most_recent_ssh_secret,
            Some(key)
        );
    }

    #[test]
    fn hides_tokens_from_the_debug_output() {
        let tokens = TrampolineTokens::new();
        let token = tokens.request(context());
        assert!(!format!("{token:?}").contains(token.as_str()));
        assert!(!format!("{tokens:?}").contains(token.as_str()));
    }
}
