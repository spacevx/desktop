use std::fmt;

use url::Url;

use super::{accounts::GitAccount, error::TrampolineError};

const URL_KEY: &str = "url";
const PROTOCOL_KEY: &str = "protocol";
const HOST_KEY: &str = "host";
const PATH_KEY: &str = "path";
pub(crate) const USERNAME_KEY: &str = "username";
pub(crate) const PASSWORD_KEY: &str = "password";
const ARRAY_SUFFIX: &str = "[]";

#[derive(Clone, Default, PartialEq, Eq)]
pub struct Credential {
    entries: Vec<(String, String)>,
}

impl fmt::Debug for Credential {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_list()
            .entries(self.entries.iter().map(|(key, _)| key))
            .finish()
    }
}

fn unnumbered(key: &str) -> Option<String> {
    let (base, index) = key.strip_suffix(']')?.rsplit_once('[')?;
    let is_numbered = !index.is_empty() && index.bytes().all(|byte| byte.is_ascii_digit());
    is_numbered.then(|| format!("{base}{ARRAY_SUFFIX}"))
}

impl Credential {
    pub fn parse(value: &str) -> Self {
        let mut credential = Self::default();
        for line in value.split('\n') {
            let line = line.strip_suffix('\r').unwrap_or(line);
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            match key.strip_suffix(ARRAY_SUFFIX) {
                Some(base) => credential.push_array_entry(base, value),
                None => credential.set(key, value),
            }
        }
        credential
    }

    fn push_array_entry(&mut self, base: &str, value: &str) {
        let key = (0..=self.entries.len())
            .map(|index| format!("{base}[{index}]"))
            .find(|key| self.get(key).is_none());
        if let Some(key) = key {
            self.entries.push((key, value.to_owned()));
        }
    }

    pub fn format(&self) -> Result<String, TrampolineError> {
        let mut formatted = String::new();
        for (key, value) in &self.entries {
            if value.contains(['\n', '\0']) {
                return Err(TrampolineError::Credential(format!(
                    "forbidden characters in credential value: {key}"
                )));
            }
            let key = unnumbered(key).unwrap_or_else(|| key.clone());
            formatted.push_str(&key);
            formatted.push('=');
            formatted.push_str(value);
            formatted.push('\n');
        }
        Ok(formatted)
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.entries
            .iter()
            .find(|(existing, _)| existing == key)
            .map(|(_, value)| value.as_str())
    }

    pub fn set(&mut self, key: impl Into<String>, value: impl Into<String>) {
        let key = key.into();
        let value = value.into();
        match self
            .entries
            .iter_mut()
            .find(|(existing, _)| *existing == key)
        {
            Some(entry) => entry.1 = value,
            None => self.entries.push((key, value)),
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.entries
            .iter()
            .map(|(key, value)| (key.as_str(), value.as_str()))
    }

    #[must_use]
    pub fn with_account(&self, account: &GitAccount) -> Self {
        let mut credential = self.clone();
        credential.set(USERNAME_KEY, account.login.as_str());
        credential.set(PASSWORD_KEY, account.token.as_str());
        credential
    }

    pub fn url(&self) -> Result<Url, TrampolineError> {
        let invalid = |_| TrampolineError::Credential("the credential has no valid URL".to_owned());
        if let Some(url) = self.get(URL_KEY).filter(|url| !url.is_empty()) {
            return Url::parse(url).map_err(invalid);
        }
        let field = |key| self.get(key).unwrap_or_default();
        let location = format!(
            "{}://{}/{}",
            field(PROTOCOL_KEY),
            field(HOST_KEY),
            field(PATH_KEY)
        );
        let mut url = Url::parse(&location).map_err(invalid)?;
        if let Some(username) = self.get(USERNAME_KEY).filter(|name| !name.is_empty()) {
            url.set_username(username).map_err(|()| {
                TrampolineError::Credential("the credential URL cannot have a username".to_owned())
            })?;
        }
        Ok(url)
    }
}

#[cfg(test)]
mod tests {
    use super::Credential;
    use crate::trampoline::accounts::GitAccount;

    fn entries(credential: &Credential) -> Vec<(&str, &str)> {
        credential.iter().collect()
    }

    #[test]
    fn expands_arrays_into_numeric_entries() {
        let credential = Credential::parse("wwwauth[]=foo\nwwwauth[]=bar");
        assert_eq!(
            entries(&credential),
            [("wwwauth[0]", "foo"), ("wwwauth[1]", "bar")]
        );
    }

    #[test]
    fn transforms_numbered_array_entries_into_unnumbered() {
        let mut credential = Credential::default();
        credential.set("wwwauth[0]", "foo");
        credential.set("wwwauth[1]", "bar");
        assert_eq!(
            credential.format().unwrap(),
            "wwwauth[]=foo\nwwwauth[]=bar\n"
        );
    }

    #[test]
    fn parses_key_value_lines_and_ignores_the_rest() {
        let credential =
            Credential::parse("protocol=https\r\nhost=example.com\nnot a pair\npath=a=b\n\n");
        assert_eq!(
            entries(&credential),
            [
                ("protocol", "https"),
                ("host", "example.com"),
                ("path", "a=b")
            ]
        );
        assert_eq!(credential.get("host"), Some("example.com"));
        assert_eq!(credential.get("username"), None);
    }

    #[test]
    fn keeps_the_position_of_a_replaced_entry() {
        let mut credential = Credential::parse("username=first\nhost=example.com\nusername=second");
        assert_eq!(
            entries(&credential),
            [("username", "second"), ("host", "example.com")]
        );
        credential.set("host", "other.example.com");
        assert_eq!(
            credential.format().unwrap(),
            "username=second\nhost=other.example.com\n"
        );
    }

    #[test]
    fn refuses_to_format_values_with_forbidden_characters() {
        for value in ["line\nbreak", "nul\0byte"] {
            let mut credential = Credential::default();
            credential.set("password", value);
            let error = credential.format().unwrap_err().to_string();
            assert!(error.contains("password"));
            assert!(!error.contains("line"));
        }
    }

    #[test]
    fn sets_the_account_on_top_of_the_received_fields() {
        let credential = Credential::parse("protocol=https\nhost=github.com\nusername=alice\n");
        let account = GitAccount {
            login: "bob".to_owned(),
            endpoint: "https://api.github.com".to_owned(),
            token: "bob-token".to_owned(),
        };
        assert_eq!(
            credential.with_account(&account).format().unwrap(),
            "protocol=https\nhost=github.com\nusername=bob\npassword=bob-token\n"
        );
    }

    #[test]
    fn builds_the_url_from_the_fields() {
        let url = |input| Credential::parse(input).url().unwrap().to_string();
        assert_eq!(
            url("protocol=https\nhost=github.com\n"),
            "https://github.com/"
        );
        assert_eq!(
            url("protocol=https\nhost=example.com:8443\npath=owner/repo.git\n"),
            "https://example.com:8443/owner/repo.git"
        );
        assert_eq!(
            url("protocol=https\nhost=example.com\nusername=mo na@corp\n"),
            "https://mo%20na%40corp@example.com/"
        );
        assert_eq!(
            url("url=https://example.com/a/b\nprotocol=http\nhost=ignored\n"),
            "https://example.com/a/b"
        );
    }

    #[test]
    fn fails_without_a_valid_url() {
        assert!(Credential::parse("host=example.com\n").url().is_err());
        assert!(Credential::parse("url=not a url\n").url().is_err());
    }

    #[test]
    fn hides_values_from_the_debug_output() {
        let credential = Credential::parse("username=mona\npassword=hunter2\n");
        let debug = format!("{credential:?}");
        assert!(debug.contains("password"));
        assert!(!debug.contains("hunter2"));
    }
}
