pub(crate) mod persistence;

use std::{cmp::Ordering, fmt};

pub use self::persistence::{accounts_from_json, accounts_to_json};
use crate::{DOT_COM_API_ENDPOINT, endpoint_host, friendly_endpoint, is_dot_com};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EmailVisibility {
    Public,
    Private,
    Unspecified,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountEmail {
    pub email: String,
    pub is_verified: bool,
    pub is_primary: bool,
    pub visibility: EmailVisibility,
}

#[derive(Clone, PartialEq, Eq)]
pub struct Account {
    pub login: String,
    pub endpoint: String,
    pub token: String,
    pub emails: Vec<AccountEmail>,
    pub avatar_url: String,
    pub id: i64,
    pub name: String,
    pub plan: Option<String>,
}

pub fn account_key(endpoint: &str, login: &str) -> String {
    format!("{endpoint}/users/{login}").to_lowercase()
}

impl Account {
    pub fn anonymous() -> Self {
        Self {
            login: String::new(),
            endpoint: DOT_COM_API_ENDPOINT.to_owned(),
            token: String::new(),
            emails: Vec::new(),
            avatar_url: String::new(),
            id: -1,
            name: String::new(),
            plan: Some("free".to_owned()),
        }
    }

    pub fn key(&self) -> String {
        account_key(&self.endpoint, &self.login)
    }

    pub fn is_same_account(&self, other: &Self) -> bool {
        self.key() == other.key()
    }

    pub fn friendly_name(&self) -> &str {
        if self.name.is_empty() {
            &self.login
        } else {
            &self.name
        }
    }

    pub fn friendly_endpoint(&self) -> String {
        friendly_endpoint(&self.endpoint)
    }

    pub fn host(&self) -> String {
        endpoint_host(&self.endpoint)
    }

    pub fn is_dot_com(&self) -> bool {
        self.endpoint == DOT_COM_API_ENDPOINT
    }

    pub fn has_token(&self) -> bool {
        !self.token.is_empty()
    }

    #[must_use]
    pub fn with_token(self, token: impl Into<String>) -> Self {
        Self {
            token: token.into(),
            ..self
        }
    }
}

impl fmt::Debug for Account {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Account")
            .field("login", &self.login)
            .field("endpoint", &self.endpoint)
            .field("id", &self.id)
            .field("has_token", &self.has_token())
            .finish_non_exhaustive()
    }
}

pub fn sort_accounts(accounts: Vec<Account>) -> Vec<Account> {
    let (mut sorted, enterprise): (Vec<Account>, Vec<Account>) =
        accounts.into_iter().partition(Account::is_dot_com);
    sorted.extend(enterprise);
    sorted
}

fn display_order(first: &Account, second: &Account) -> Ordering {
    let first_dot_com = is_dot_com(&first.endpoint);
    let second_dot_com = is_dot_com(&second.endpoint);
    second_dot_com.cmp(&first_dot_com).then_with(|| {
        first
            .host()
            .to_lowercase()
            .cmp(&second.host().to_lowercase())
    })
}

pub fn sort_accounts_for_display(accounts: &[Account]) -> Vec<Account> {
    let mut sorted = accounts.to_vec();
    sorted.sort_by(display_order);
    sorted
}

#[cfg(test)]
mod tests {
    use super::*;

    fn account(login: &str, endpoint: &str) -> Account {
        Account {
            login: login.to_owned(),
            endpoint: endpoint.to_owned(),
            token: "secret-token".to_owned(),
            emails: Vec::new(),
            avatar_url: String::new(),
            id: 1,
            name: String::new(),
            plan: None,
        }
    }

    #[test]
    fn identifies_accounts_by_endpoint_and_login_regardless_of_case() {
        let first = account("Mona", "https://api.github.com");
        let second = account("mona", "https://API.github.com");
        assert!(first.is_same_account(&second));
        assert_eq!(first.key(), "https://api.github.com/users/mona");
    }

    #[test]
    fn falls_back_to_the_login_for_the_friendly_name() {
        let mut mona = account("mona", DOT_COM_API_ENDPOINT);
        assert_eq!(mona.friendly_name(), "mona");
        mona.name = "Mona Lisa".to_owned();
        assert_eq!(mona.friendly_name(), "Mona Lisa");
    }

    #[test]
    fn matches_the_friendly_endpoint() {
        let enterprise = account("mona", "https://ghe.example.com/api/v3");
        assert_eq!(enterprise.friendly_endpoint(), "ghe.example.com");
        assert_eq!(
            account("mona", DOT_COM_API_ENDPOINT).friendly_endpoint(),
            "GitHub.com"
        );
    }

    #[test]
    fn keeps_the_token_out_of_debug_output() {
        assert!(!format!("{:?}", account("mona", DOT_COM_API_ENDPOINT)).contains("secret"));
    }

    #[test]
    fn sorts_github_com_accounts_first_keeping_insertion_order() {
        let sorted = sort_accounts(vec![
            account("one", "https://ghe.example.com/api/v3"),
            account("two", DOT_COM_API_ENDPOINT),
            account("three", "https://another.example.com/api/v3"),
            account("four", DOT_COM_API_ENDPOINT),
        ]);
        let logins: Vec<&str> = sorted
            .iter()
            .map(|account| account.login.as_str())
            .collect();
        assert_eq!(logins, ["two", "four", "one", "three"]);
    }

    #[test]
    fn sorts_accounts_for_display_by_host() {
        let sorted = sort_accounts_for_display(&[
            account("one", "https://zeta.example.com/api/v3"),
            account("two", "https://alpha.example.com/api/v3"),
            account("three", DOT_COM_API_ENDPOINT),
        ]);
        let logins: Vec<&str> = sorted
            .iter()
            .map(|account| account.login.as_str())
            .collect();
        assert_eq!(logins, ["three", "two", "one"]);
    }
}
