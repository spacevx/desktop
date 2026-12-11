use crate::Account;

const RELEASE_APPLICATION_NAME: &str = "GitHub Desktop Native";
const DEVELOPMENT_APPLICATION_NAME: &str = "GitHub Desktop Native Dev";
const GENERIC_USERNAME_PREFIX: &str = "genericGitAuth/username/";

const fn application_name() -> &'static str {
    if cfg!(debug_assertions) {
        DEVELOPMENT_APPLICATION_NAME
    } else {
        RELEASE_APPLICATION_NAME
    }
}

pub fn key_for_endpoint(endpoint: &str) -> String {
    format!("{} - {endpoint}", application_name())
}

pub fn key_for_account(account: &Account) -> String {
    key_for_endpoint(&account.endpoint)
}

pub fn generic_username_key(endpoint: &str) -> String {
    format!("{GENERIC_USERNAME_PREFIX}{endpoint}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_keys_after_the_application_and_the_endpoint() {
        assert_eq!(
            key_for_endpoint("https://api.github.com"),
            "GitHub Desktop Native Dev - https://api.github.com"
        );
        let mut account = Account::anonymous();
        account.endpoint = "https://ghe.example.com/api/v3".to_owned();
        assert_eq!(
            key_for_account(&account),
            "GitHub Desktop Native Dev - https://ghe.example.com/api/v3"
        );
    }

    #[test]
    fn prefixes_generic_usernames() {
        assert_eq!(
            generic_username_key("https://example.com"),
            "genericGitAuth/username/https://example.com"
        );
    }
}
