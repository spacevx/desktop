use std::ffi::OsString;

pub(crate) const CREDENTIAL_HELPER_ARGUMENT: &str = "--credential-helper";
pub(crate) const TOKEN_VARIABLE: &str = "DESKTOP_TRAMPOLINE_TOKEN";
const IDENTIFIER_VARIABLE: &str = "DESKTOP_TRAMPOLINE_IDENTIFIER";
const SEPARATOR: u8 = 0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mode {
    Askpass,
    CredentialHelper,
}

impl Mode {
    const fn identifier(self) -> &'static str {
        match self {
            Self::Askpass => "ASKPASS",
            Self::CredentialHelper => "CREDENTIALHELPER",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Invocation {
    pub(crate) mode: Mode,
    pub(crate) arguments: Vec<String>,
}

impl Invocation {
    pub(crate) fn from_arguments(arguments: impl IntoIterator<Item = OsString>) -> Self {
        let mut arguments: Vec<String> = arguments
            .into_iter()
            .map(|argument| argument.to_string_lossy().into_owned())
            .collect();
        let is_credential_helper = arguments
            .first()
            .is_some_and(|argument| argument == CREDENTIAL_HELPER_ARGUMENT);
        if is_credential_helper {
            arguments.remove(0);
        }
        Self {
            mode: if is_credential_helper {
                Mode::CredentialHelper
            } else {
                Mode::Askpass
            },
            arguments,
        }
    }

    pub(crate) fn encode(&self, token: Option<&str>, stdin: &[u8]) -> Vec<u8> {
        let mut variables = vec![format!("{IDENTIFIER_VARIABLE}={}", self.mode.identifier())];
        variables.extend(token.map(|token| format!("{TOKEN_VARIABLE}={token}")));
        let mut request = Vec::new();
        let mut push = |value: &[u8]| {
            request.extend_from_slice(until_separator(value));
            request.push(SEPARATOR);
        };
        push(self.arguments.len().to_string().as_bytes());
        for argument in &self.arguments {
            push(argument.as_bytes());
        }
        push(variables.len().to_string().as_bytes());
        for variable in &variables {
            push(variable.as_bytes());
        }
        push(stdin);
        request
    }
}

pub(crate) fn until_separator(bytes: &[u8]) -> &[u8] {
    bytes
        .split(|byte| *byte == SEPARATOR)
        .next()
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;

    use super::{Invocation, Mode, until_separator};

    fn invocation(arguments: &[&str]) -> Invocation {
        Invocation::from_arguments(arguments.iter().map(OsString::from))
    }

    #[test]
    fn asks_for_a_secret_by_default() {
        let invocation = invocation(&["Enter passphrase for key 'id_rsa': "]);
        assert_eq!(invocation.mode, Mode::Askpass);
        assert_eq!(
            invocation.encode(Some("123456"), b"ignored by the caller"),
            b"1\0Enter passphrase for key 'id_rsa': \x002\0DESKTOP_TRAMPOLINE_IDENTIFIER=ASKPASS\0DESKTOP_TRAMPOLINE_TOKEN=123456\0ignored by the caller\0"
        );
    }

    #[test]
    fn acts_as_a_credential_helper_when_asked_to() {
        let invocation = invocation(&["--credential-helper", "get"]);
        assert_eq!(invocation.mode, Mode::CredentialHelper);
        assert_eq!(invocation.arguments, ["get"]);
        assert_eq!(
            invocation.encode(Some("t"), b"protocol=https\nhost=example.com\n\n"),
            b"1\0get\x002\0DESKTOP_TRAMPOLINE_IDENTIFIER=CREDENTIALHELPER\0DESKTOP_TRAMPOLINE_TOKEN=t\0protocol=https\nhost=example.com\n\n\0"
        );
    }

    #[test]
    fn only_recognizes_the_marker_as_the_first_argument() {
        let invocation = invocation(&["get", "--credential-helper"]);
        assert_eq!(invocation.mode, Mode::Askpass);
        assert_eq!(invocation.arguments, ["get", "--credential-helper"]);
    }

    #[test]
    fn sends_only_the_identifier_without_a_token_or_arguments() {
        assert_eq!(
            invocation(&[]).encode(None, b""),
            b"0\x001\0DESKTOP_TRAMPOLINE_IDENTIFIER=ASKPASS\0\0"
        );
    }

    #[test]
    fn cuts_values_at_the_first_separator() {
        assert_eq!(until_separator(b"abc\0def"), b"abc");
        assert_eq!(until_separator(b""), b"");
        let request = invocation(&["--credential-helper", "get"]).encode(None, b"a\0b");
        assert!(request.ends_with(b"=CREDENTIALHELPER\0a\0"));
    }
}
