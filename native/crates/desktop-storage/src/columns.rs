use std::{
    path::Path,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use desktop_models::{AccountKind, ForkContributionTarget, RepositoryPermission};

use crate::StorageError;

fn invalid(column: &'static str, value: String) -> StorageError {
    StorageError::InvalidValue { column, value }
}

pub(crate) const fn account_kind_text(kind: AccountKind) -> &'static str {
    match kind {
        AccountKind::User => "User",
        AccountKind::Organization => "Organization",
    }
}

pub(crate) fn account_kind(text: &str) -> Result<AccountKind, StorageError> {
    match text {
        "User" => Ok(AccountKind::User),
        "Organization" => Ok(AccountKind::Organization),
        _ => Err(invalid("owners.kind", text.to_owned())),
    }
}

pub(crate) const fn permission_text(permission: RepositoryPermission) -> &'static str {
    match permission {
        RepositoryPermission::Read => "read",
        RepositoryPermission::Write => "write",
        RepositoryPermission::Admin => "admin",
    }
}

pub(crate) fn permission(text: &str) -> Result<RepositoryPermission, StorageError> {
    match text {
        "read" => Ok(RepositoryPermission::Read),
        "write" => Ok(RepositoryPermission::Write),
        "admin" => Ok(RepositoryPermission::Admin),
        _ => Err(invalid("github_repositories.permission", text.to_owned())),
    }
}

pub(crate) const fn fork_contribution_target_text(target: ForkContributionTarget) -> &'static str {
    match target {
        ForkContributionTarget::Parent => "parent",
        ForkContributionTarget::Own => "self",
    }
}

pub(crate) fn fork_contribution_target(text: &str) -> Result<ForkContributionTarget, StorageError> {
    match text {
        "parent" => Ok(ForkContributionTarget::Parent),
        "self" => Ok(ForkContributionTarget::Own),
        _ => Err(invalid(
            "repositories.fork_contribution_target",
            text.to_owned(),
        )),
    }
}

pub(crate) fn path_text(path: &Path) -> Result<&str, StorageError> {
    path.to_str()
        .ok_or_else(|| StorageError::NonUnicodePath(path.to_path_buf()))
}

pub(crate) fn milliseconds(time: SystemTime) -> Result<i64, StorageError> {
    let milliseconds = match time.duration_since(UNIX_EPOCH) {
        Ok(elapsed) => i64::try_from(elapsed.as_millis()),
        Err(error) => i64::try_from(error.duration().as_millis()).map(i64::wrapping_neg),
    };
    milliseconds.map_err(|_| StorageError::TimestampOutOfRange)
}

pub(crate) fn time(milliseconds: i64) -> Result<SystemTime, StorageError> {
    let magnitude = Duration::from_millis(milliseconds.unsigned_abs());
    let time = if milliseconds < 0 {
        UNIX_EPOCH.checked_sub(magnitude)
    } else {
        UNIX_EPOCH.checked_add(magnitude)
    };
    time.ok_or(StorageError::TimestampOutOfRange)
}

#[cfg(test)]
mod tests {
    use std::{
        ffi::OsString,
        os::windows::ffi::OsStringExt,
        path::{Path, PathBuf},
        time::{Duration, UNIX_EPOCH},
    };

    use desktop_models::{AccountKind, ForkContributionTarget, RepositoryPermission};

    use super::{
        account_kind, account_kind_text, fork_contribution_target, fork_contribution_target_text,
        milliseconds, path_text, permission, permission_text, time,
    };
    use crate::StorageError;

    #[test]
    fn round_trips_every_enum_through_its_stored_text() {
        for kind in [AccountKind::User, AccountKind::Organization] {
            assert_eq!(account_kind(account_kind_text(kind)).unwrap(), kind);
        }
        for value in [
            RepositoryPermission::Read,
            RepositoryPermission::Write,
            RepositoryPermission::Admin,
        ] {
            assert_eq!(permission(permission_text(value)).unwrap(), value);
        }
        for target in [ForkContributionTarget::Parent, ForkContributionTarget::Own] {
            let text = fork_contribution_target_text(target);
            assert_eq!(fork_contribution_target(text).unwrap(), target);
        }
    }

    #[test]
    fn stores_the_same_text_as_the_typescript_application() {
        assert_eq!(account_kind_text(AccountKind::Organization), "Organization");
        assert_eq!(permission_text(RepositoryPermission::Admin), "admin");
        assert_eq!(
            fork_contribution_target_text(ForkContributionTarget::Own),
            "self"
        );
    }

    #[test]
    fn rejects_unknown_enum_text() {
        assert!(matches!(
            account_kind("Bot"),
            Err(StorageError::InvalidValue {
                column: "owners.kind",
                ..
            })
        ));
        assert!(permission("owner").is_err());
        assert!(fork_contribution_target("upstream").is_err());
    }

    #[test]
    fn converts_times_to_unix_milliseconds_and_back() {
        let after = UNIX_EPOCH + Duration::from_millis(1_700_000_000_123);
        assert_eq!(milliseconds(after).unwrap(), 1_700_000_000_123);
        assert_eq!(time(1_700_000_000_123).unwrap(), after);

        let before = UNIX_EPOCH - Duration::from_millis(5_000);
        assert_eq!(milliseconds(before).unwrap(), -5_000);
        assert_eq!(time(-5_000).unwrap(), before);
        assert_eq!(time(0).unwrap(), UNIX_EPOCH);
    }

    #[test]
    fn truncates_times_to_the_millisecond() {
        let precise = UNIX_EPOCH + Duration::from_micros(1_999);
        assert_eq!(milliseconds(precise).unwrap(), 1);
    }

    #[test]
    fn rejects_a_timestamp_outside_the_system_range() {
        assert!(matches!(
            time(i64::MAX),
            Err(StorageError::TimestampOutOfRange)
        ));
    }

    #[test]
    fn reads_a_unicode_path_as_text() {
        assert_eq!(path_text(Path::new(r"C:\dépôt")).unwrap(), r"C:\dépôt");
    }

    #[test]
    fn rejects_a_path_that_is_not_valid_unicode() {
        let unpaired_surrogate = [0x0043, 0x003A, 0x005C, 0xD800];
        let path = PathBuf::from(OsString::from_wide(&unpaired_surrogate));
        assert!(matches!(
            path_text(&path),
            Err(StorageError::NonUnicodePath(rejected)) if rejected == path
        ));
    }
}
