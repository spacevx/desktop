use std::fmt;

use thiserror::Error;
use windows::{
    Win32::{
        Foundation::ERROR_NOT_FOUND,
        Security::Credentials::{
            CRED_PERSIST_ENTERPRISE, CRED_TYPE_GENERIC, CREDENTIALW, CredDeleteW, CredFree,
            CredReadW, CredWriteW,
        },
    },
    core::{HSTRING, PWSTR},
};

#[derive(Debug, Error)]
pub enum CredentialError {
    #[error("cannot access the Windows Credential Manager: {0}")]
    Manager(#[from] windows::core::Error),
    #[error("the secret is too large for the Windows Credential Manager")]
    TooLarge,
}

#[derive(Clone, PartialEq, Eq)]
pub struct GenericCredential {
    pub user_name: String,
    pub secret: Vec<u8>,
}

impl fmt::Debug for GenericCredential {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("GenericCredential")
            .field("user_name", &self.user_name)
            .finish_non_exhaustive()
    }
}

struct OwnedCredential(*mut CREDENTIALW);

impl Drop for OwnedCredential {
    fn drop(&mut self) {
        free_credential(self.0);
    }
}

#[expect(
    unsafe_code,
    reason = "the pointer was returned by a successful CredReadW and is freed exactly once by its owner"
)]
fn free_credential(credential: *mut CREDENTIALW) {
    unsafe { CredFree(credential.cast_const().cast()) };
}

impl OwnedCredential {
    #[expect(
        unsafe_code,
        reason = "CredReadW succeeded, so the pointer refers to a CREDENTIALW that lives until CredFree"
    )]
    fn credential(&self) -> &CREDENTIALW {
        unsafe { &*self.0 }
    }

    #[expect(
        unsafe_code,
        reason = "the blob pointer and its size come from the same CREDENTIALW, which outlives the slice"
    )]
    fn secret(&self) -> Vec<u8> {
        let credential = self.credential();
        let length = usize::try_from(credential.CredentialBlobSize).unwrap_or_default();
        if credential.CredentialBlob.is_null() || length == 0 {
            return Vec::new();
        }
        unsafe { std::slice::from_raw_parts(credential.CredentialBlob, length) }.to_vec()
    }

    #[expect(
        unsafe_code,
        reason = "the user name is a null-terminated wide string owned by the CREDENTIALW"
    )]
    fn user_name(&self) -> String {
        let user_name = self.credential().UserName;
        if user_name.is_null() {
            return String::new();
        }
        unsafe { user_name.to_string() }.unwrap_or_default()
    }
}

fn is_not_found(error: &windows::core::Error) -> bool {
    error.code() == ERROR_NOT_FOUND.to_hresult()
}

#[expect(
    unsafe_code,
    reason = "the target is a null-terminated wide string and the out pointer is a valid local"
)]
fn read(target: &HSTRING) -> windows::core::Result<OwnedCredential> {
    let mut credential = std::ptr::null_mut();
    unsafe { CredReadW(target, CRED_TYPE_GENERIC, None, &raw mut credential) }?;
    Ok(OwnedCredential(credential))
}

#[expect(
    unsafe_code,
    reason = "every pointer in the CREDENTIALW refers to a buffer the caller keeps alive during the call"
)]
fn write(credential: &CREDENTIALW) -> windows::core::Result<()> {
    unsafe { CredWriteW(credential, 0) }
}

#[expect(
    unsafe_code,
    reason = "the target is a null-terminated wide string that outlives the call"
)]
fn delete(target: &HSTRING) -> windows::core::Result<()> {
    unsafe { CredDeleteW(target, CRED_TYPE_GENERIC, None) }
}

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn read_generic_credential(target: &str) -> Result<Option<GenericCredential>, CredentialError> {
    match read(&HSTRING::from(target)) {
        Ok(credential) => Ok(Some(GenericCredential {
            user_name: credential.user_name(),
            secret: credential.secret(),
        })),
        Err(error) if is_not_found(&error) => Ok(None),
        Err(error) => Err(error.into()),
    }
}

pub fn write_generic_credential(
    target: &str,
    user_name: &str,
    secret: &[u8],
) -> Result<(), CredentialError> {
    let size = u32::try_from(secret.len()).map_err(|_| CredentialError::TooLarge)?;
    let mut target = wide(target);
    let mut user_name = wide(user_name);
    let mut blob = secret.to_vec();
    let credential = CREDENTIALW {
        Type: CRED_TYPE_GENERIC,
        TargetName: PWSTR(target.as_mut_ptr()),
        UserName: PWSTR(user_name.as_mut_ptr()),
        CredentialBlobSize: size,
        CredentialBlob: blob.as_mut_ptr(),
        Persist: CRED_PERSIST_ENTERPRISE,
        ..CREDENTIALW::default()
    };
    write(&credential)?;
    Ok(())
}

pub fn delete_generic_credential(target: &str) -> Result<bool, CredentialError> {
    match delete(&HSTRING::from(target)) {
        Ok(()) => Ok(true),
        Err(error) if is_not_found(&error) => Ok(false),
        Err(error) => Err(error.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::{delete_generic_credential, read_generic_credential, write_generic_credential};

    fn unique_target(name: &str) -> String {
        format!(
            "GitHub Desktop Native Tests - {name} {}/mona",
            std::process::id()
        )
    }

    #[test]
    fn writes_reads_and_deletes_a_generic_credential() {
        let target = unique_target("round trip");
        write_generic_credential(&target, "mona", "s3cr\u{e9}t".as_bytes()).unwrap();
        let stored = read_generic_credential(&target).unwrap().unwrap();
        assert_eq!(stored.user_name, "mona");
        assert_eq!(stored.secret, "s3cr\u{e9}t".as_bytes());
        write_generic_credential(&target, "mona", b"updated").unwrap();
        assert_eq!(
            read_generic_credential(&target).unwrap().unwrap().secret,
            b"updated"
        );
        assert!(delete_generic_credential(&target).unwrap());
        assert_eq!(read_generic_credential(&target).unwrap(), None);
    }

    #[test]
    fn reports_missing_credentials_without_an_error() {
        let target = unique_target("missing");
        assert_eq!(read_generic_credential(&target).unwrap(), None);
        assert!(!delete_generic_credential(&target).unwrap());
    }

    #[test]
    fn hides_the_secret_from_debug_output() {
        let credential = super::GenericCredential {
            user_name: "mona".to_owned(),
            secret: b"hunter2".to_vec(),
        };
        assert!(!format!("{credential:?}").contains("hunter2"));
    }
}
