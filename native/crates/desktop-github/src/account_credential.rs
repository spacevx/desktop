use serde_json::{Map, Value, json};
use thiserror::Error;

use crate::{MAXIMUM_SAFE_INTEGER, OAuthToken, is_token};

const PREFIX: &str = "github-desktop-oauth:";
const VERSION: u64 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
#[error("Unable to read stored OAuth credentials. Please sign in again.")]
pub struct UnreadableCredential;

pub fn serialize_account_credential(credential: Option<&OAuthToken>) -> String {
    match credential {
        Some(token) if token.refresh_token.is_none() => token.access_token.clone(),
        Some(token) => versioned(&json!({
            "accessToken": token.access_token,
            "refreshToken": token.refresh_token,
            "expiresAt": token.expires_at,
            "refreshTokenExpiresAt": token.refresh_token_expires_at,
        })),
        None => versioned(&Value::Null),
    }
}

fn versioned(credential: &Value) -> String {
    let mut credential = credential.clone();
    if let Some(object) = credential.as_object_mut() {
        object.retain(|_, value| !value.is_null());
    }
    format!(
        "{PREFIX}{}",
        json!({ "version": VERSION, "credential": credential })
    )
}

fn token(object: &Map<String, Value>, key: &str) -> Option<String> {
    object
        .get(key)?
        .as_str()
        .filter(|text| is_token(text))
        .map(str::to_owned)
}

fn expiry(object: &Map<String, Value>, key: &str) -> Result<Option<u64>, UnreadableCredential> {
    match object.get(key) {
        None => Ok(None),
        Some(value) => value
            .as_u64()
            .filter(|number| *number <= MAXIMUM_SAFE_INTEGER)
            .map(Some)
            .ok_or(UnreadableCredential),
    }
}

fn rotating(credential: &Map<String, Value>) -> Result<OAuthToken, UnreadableCredential> {
    let access_token = token(credential, "accessToken").ok_or(UnreadableCredential)?;
    let refresh_token = token(credential, "refreshToken").ok_or(UnreadableCredential)?;
    Ok(OAuthToken {
        access_token,
        refresh_token: Some(refresh_token),
        expires_at: expiry(credential, "expiresAt")?,
        refresh_token_expires_at: expiry(credential, "refreshTokenExpiresAt")?,
    })
}

pub fn deserialize_account_credential(
    value: Option<&str>,
) -> Result<Option<OAuthToken>, UnreadableCredential> {
    let Some(value) = value.filter(|value| !value.is_empty()) else {
        return Ok(None);
    };
    let Some(serialized) = value.strip_prefix(PREFIX) else {
        return Ok(Some(OAuthToken::from_access_token(value)));
    };
    let record: Value = serde_json::from_str(serialized).map_err(|_| UnreadableCredential)?;
    let record = record.as_object().ok_or(UnreadableCredential)?;
    if record.get("version").and_then(Value::as_u64) != Some(VERSION) {
        return Err(UnreadableCredential);
    }
    match record.get("credential") {
        Some(Value::Null) => Ok(None),
        Some(Value::Object(credential)) => rotating(credential).map(Some),
        Some(_) | None => Err(UnreadableCredential),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rotating_token() -> OAuthToken {
        OAuthToken {
            access_token: "access".to_owned(),
            refresh_token: Some("refresh".to_owned()),
            expires_at: Some(1_700_000_000_000),
            refresh_token_expires_at: None,
        }
    }

    #[test]
    fn stores_legacy_tokens_verbatim() {
        let token = OAuthToken::from_access_token("legacy");
        assert_eq!(serialize_account_credential(Some(&token)), "legacy");
        assert_eq!(
            deserialize_account_credential(Some("legacy")),
            Ok(Some(token))
        );
    }

    #[test]
    fn round_trips_rotating_credentials() {
        let token = rotating_token();
        let serialized = serialize_account_credential(Some(&token));
        assert!(serialized.starts_with(PREFIX));
        assert_eq!(
            deserialize_account_credential(Some(&serialized)),
            Ok(Some(token))
        );
    }

    #[test]
    fn reads_missing_and_invalidated_credentials_as_absent() {
        assert_eq!(deserialize_account_credential(None), Ok(None));
        assert_eq!(deserialize_account_credential(Some("")), Ok(None));
        let invalidated = serialize_account_credential(None);
        assert_eq!(deserialize_account_credential(Some(&invalidated)), Ok(None));
    }

    #[test]
    fn rejects_malformed_records_without_exposing_them() {
        for value in [
            "github-desktop-oauth:secret",
            "github-desktop-oauth:{\"version\":2,\"credential\":null}",
            "github-desktop-oauth:{\"version\":1,\"credential\":{\"accessToken\":\"a\"}}",
            "github-desktop-oauth:{\"version\":1,\"credential\":{\"accessToken\":\"a\",\"refreshToken\":\"r\",\"expiresAt\":-1}}",
        ] {
            let error = deserialize_account_credential(Some(value)).unwrap_err();
            assert!(!error.to_string().contains("secret"));
        }
    }
}
