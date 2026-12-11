use super::error_kind::GitErrorKind;

pub const AUTHENTICATION_ERRORS: [GitErrorKind; 4] = [
    GitErrorKind::HttpsAuthenticationFailed,
    GitErrorKind::SshAuthenticationFailed,
    GitErrorKind::HttpsRepositoryNotFound,
    GitErrorKind::SshRepositoryNotFound,
];

pub const fn env_for_authentication() -> [(&'static str, &'static str); 1] {
    [("GIT_TERMINAL_PROMPT", "0")]
}
