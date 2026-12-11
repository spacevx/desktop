use serde_json::{Map, Value, json};

use super::{Account, AccountEmail, EmailVisibility};
use crate::GitHubError;

fn visibility(value: Option<&Value>) -> EmailVisibility {
    match value.and_then(Value::as_str) {
        Some("public") => EmailVisibility::Public,
        Some("private") => EmailVisibility::Private,
        Some(_) | None => EmailVisibility::Unspecified,
    }
}

fn visibility_json(visibility: EmailVisibility) -> Value {
    match visibility {
        EmailVisibility::Public => json!("public"),
        EmailVisibility::Private => json!("private"),
        EmailVisibility::Unspecified => Value::Null,
    }
}

fn email(value: &Value) -> Option<AccountEmail> {
    let object = value.as_object()?;
    Some(AccountEmail {
        email: object.get("email")?.as_str()?.to_owned(),
        is_verified: object
            .get("verified")
            .and_then(Value::as_bool)
            .unwrap_or_default(),
        is_primary: object
            .get("primary")
            .and_then(Value::as_bool)
            .unwrap_or_default(),
        visibility: visibility(object.get("visibility")),
    })
}

pub(crate) fn parse_emails(value: &Value) -> Vec<AccountEmail> {
    value
        .as_array()
        .map_or_else(Vec::new, |emails| emails.iter().filter_map(email).collect())
}

fn text(object: &Map<String, Value>, key: &str) -> Option<String> {
    object.get(key)?.as_str().map(str::to_owned)
}

fn account(value: &Value) -> Option<Account> {
    let object = value.as_object()?;
    Some(Account {
        login: text(object, "login")?,
        endpoint: text(object, "endpoint")?,
        token: String::new(),
        emails: object.get("emails").map_or_else(Vec::new, parse_emails),
        avatar_url: text(object, "avatarURL").unwrap_or_default(),
        id: object.get("id")?.as_i64()?,
        name: text(object, "name").unwrap_or_default(),
        plan: text(object, "plan"),
    })
}

pub fn accounts_from_json(text: &str) -> Result<Vec<Account>, GitHubError> {
    let value: Value = serde_json::from_str(text).map_err(|_| GitHubError::InvalidResponse)?;
    let accounts = value.as_array().ok_or(GitHubError::InvalidResponse)?;
    accounts
        .iter()
        .map(|value| account(value).ok_or(GitHubError::InvalidResponse))
        .collect()
}

fn email_json(email: &AccountEmail) -> Value {
    json!({
        "email": email.email,
        "verified": email.is_verified,
        "primary": email.is_primary,
        "visibility": visibility_json(email.visibility),
    })
}

fn account_json(account: &Account) -> Value {
    let mut value = json!({
        "token": "",
        "login": account.login,
        "endpoint": account.endpoint,
        "emails": account.emails.iter().map(email_json).collect::<Vec<_>>(),
        "avatarURL": account.avatar_url,
        "id": account.id,
        "name": account.name,
    });
    if let (Some(plan), Some(object)) = (&account.plan, value.as_object_mut()) {
        object.insert("plan".to_owned(), json!(plan));
    }
    value
}

pub fn accounts_to_json(accounts: &[Account]) -> String {
    Value::Array(accounts.iter().map(account_json).collect()).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mona() -> Account {
        Account {
            login: "mona".to_owned(),
            endpoint: "https://api.github.com".to_owned(),
            token: "secret-token".to_owned(),
            emails: vec![AccountEmail {
                email: "mona@example.com".to_owned(),
                is_verified: true,
                is_primary: true,
                visibility: EmailVisibility::Public,
            }],
            avatar_url: "https://avatars.githubusercontent.com/u/1".to_owned(),
            id: 1,
            name: "Mona Lisa".to_owned(),
            plan: Some("pro".to_owned()),
        }
    }

    #[test]
    fn writes_users_without_their_tokens() {
        let text = accounts_to_json(&[mona()]);
        assert!(!text.contains("secret"));
        let restored = accounts_from_json(&text).unwrap();
        assert_eq!(restored, vec![mona().with_token("")]);
    }

    #[test]
    fn reads_the_users_written_by_github_desktop() {
        let text = r#"[{"token":"","login":"hubot","endpoint":"https://ghe.example.com/api/v3","emails":[{"email":"hubot@example.com","verified":true,"primary":false,"visibility":null}],"avatarURL":"","id":7,"name":"Hubot"}]"#;
        let accounts = accounts_from_json(text).unwrap();
        let [hubot] = accounts.as_slice() else {
            panic!("expected one account");
        };
        assert_eq!(hubot.login, "hubot");
        assert_eq!(hubot.id, 7);
        assert_eq!(hubot.plan, None);
        assert_eq!(hubot.emails.len(), 1);
        assert_eq!(
            hubot.emails.first().map(|email| email.visibility),
            Some(EmailVisibility::Unspecified)
        );
    }

    #[test]
    fn rejects_users_that_cannot_be_read() {
        assert!(accounts_from_json("{}").is_err());
        assert!(accounts_from_json(r#"[{"login":"x"}]"#).is_err());
    }
}
