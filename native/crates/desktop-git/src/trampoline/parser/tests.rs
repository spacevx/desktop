use super::{TrampolineCommandParser, TrampolineLimits};
use crate::trampoline::{command::TrampolineCommandIdentifier, error::TrampolineRequestError};

const ASKPASS_REQUEST: &[u8] =
    b"1\0Username for 'https://example.com': \x002\0DESKTOP_TRAMPOLINE_IDENTIFIER=ASKPASS\0DESKTOP_TRAMPOLINE_TOKEN=123456\0\0";

fn parse(request: &[u8]) -> Result<TrampolineCommandParser, TrampolineRequestError> {
    let mut parser = TrampolineCommandParser::default();
    parser.push_bytes(request)?;
    Ok(parser)
}

#[test]
fn builds_a_command_from_a_complete_request() {
    let command = parse(ASKPASS_REQUEST).unwrap().into_command().unwrap();
    assert_eq!(command.identifier, TrampolineCommandIdentifier::Askpass);
    assert_eq!(command.token, "123456");
    assert_eq!(command.parameters, ["Username for 'https://example.com': "]);
    assert_eq!(command.stdin, "");
    assert_eq!(command.environment_variables.len(), 2);
}

#[test]
fn accepts_a_request_split_at_any_byte() {
    let mut parser = TrampolineCommandParser::default();
    for byte in ASKPASS_REQUEST {
        assert!(!parser.has_finished());
        parser.push_bytes(&[*byte]).unwrap();
    }
    assert!(parser.has_finished());
    let command = parser.into_command().unwrap();
    assert_eq!(command.parameters.len(), 1);
    assert_eq!(command.token, "123456");
}

#[test]
fn reads_standard_input_of_a_credential_helper() {
    let request = b"1\0get\x002\0DESKTOP_TRAMPOLINE_IDENTIFIER=CREDENTIALHELPER\0DESKTOP_TRAMPOLINE_TOKEN=a=b\0protocol=https\nhost=example.com\n\n\0";
    let command = parse(request).unwrap().into_command().unwrap();
    assert_eq!(
        command.identifier,
        TrampolineCommandIdentifier::CredentialHelper
    );
    assert_eq!(command.token, "a=b");
    assert_eq!(command.parameters, ["get"]);
    assert_eq!(command.stdin, "protocol=https\nhost=example.com\n\n");
}

#[test]
fn skips_the_parameters_and_variables_when_their_count_is_zero() {
    let parser = parse(b"0\x000\0input\0").unwrap();
    assert!(parser.has_finished());
    assert_eq!(
        parser.into_command().unwrap_err(),
        TrampolineRequestError::MissingIdentifier
    );
}

#[test]
fn processes_values_one_at_a_time() {
    let mut parser = TrampolineCommandParser::default();
    for value in [
        "2",
        "first",
        "second",
        "2",
        "DESKTOP_TRAMPOLINE_TOKEN=token",
        "DESKTOP_TRAMPOLINE_IDENTIFIER=ASKPASS",
        "",
    ] {
        parser.process_value(value).unwrap();
    }
    let command = parser.into_command().unwrap();
    assert_eq!(command.parameters, ["first", "second"]);
}

#[test]
fn refuses_to_build_an_unfinished_command() {
    let parser = parse(b"1\0prompt\x001\0").unwrap();
    assert!(!parser.has_finished());
    assert_eq!(
        parser.into_command().unwrap_err(),
        TrampolineRequestError::Unfinished
    );
}

#[test]
fn rejects_unknown_identifiers_and_missing_tokens() {
    let unsupported = parse(b"0\x001\0DESKTOP_TRAMPOLINE_IDENTIFIER=OTHER\0\0").unwrap();
    assert_eq!(
        unsupported.into_command().unwrap_err(),
        TrampolineRequestError::UnsupportedIdentifier
    );
    let without_token = parse(b"0\x001\0DESKTOP_TRAMPOLINE_IDENTIFIER=ASKPASS\0\0").unwrap();
    assert_eq!(
        without_token.into_command().unwrap_err(),
        TrampolineRequestError::MissingToken
    );
}

#[test]
fn rejects_malformed_counts_and_variables() {
    assert_eq!(
        parse(b"one\0").unwrap_err(),
        TrampolineRequestError::InvalidParameterCount
    );
    assert_eq!(
        parse(b"-1\0").unwrap_err(),
        TrampolineRequestError::InvalidParameterCount
    );
    assert_eq!(
        parse(b"0\0many\0").unwrap_err(),
        TrampolineRequestError::InvalidEnvironmentVariableCount
    );
    assert_eq!(
        parse(b"0\x001\0NOVALUE\0").unwrap_err(),
        TrampolineRequestError::MalformedEnvironmentVariable
    );
    assert_eq!(
        parse(b"0\x001\0=value\0").unwrap_err(),
        TrampolineRequestError::MalformedEnvironmentVariable
    );
}

#[test]
fn rejects_values_received_after_the_end() {
    assert_eq!(
        parse(b"0\x000\0\0extra\0").unwrap_err(),
        TrampolineRequestError::AlreadyFinished
    );
}

#[test]
fn enforces_the_limits() {
    let limits = TrampolineLimits {
        max_parameters: 2,
        max_environment_variables: 1,
        max_request_bytes: 16,
    };
    let mut parser = TrampolineCommandParser::new(limits);
    assert_eq!(
        parser.push_bytes(b"3\0").unwrap_err(),
        TrampolineRequestError::TooManyValues
    );
    let mut parser = TrampolineCommandParser::new(limits);
    assert_eq!(
        parser.push_bytes(b"0\x002\0").unwrap_err(),
        TrampolineRequestError::TooManyValues
    );
    let mut parser = TrampolineCommandParser::new(limits);
    parser.push_bytes(b"1\0").unwrap();
    assert_eq!(
        parser.push_bytes(&[b'a'; 15]).unwrap_err(),
        TrampolineRequestError::TooLarge
    );
}

#[test]
fn replaces_invalid_text_instead_of_failing() {
    let command = parse(
        b"1\0\xff\x002\0DESKTOP_TRAMPOLINE_IDENTIFIER=ASKPASS\0DESKTOP_TRAMPOLINE_TOKEN=t\0\0",
    )
    .unwrap()
    .into_command()
    .unwrap();
    assert_eq!(command.parameters, ["\u{fffd}"]);
}

#[test]
fn hides_secrets_from_the_debug_output() {
    let request = b"1\0store\x002\0DESKTOP_TRAMPOLINE_IDENTIFIER=CREDENTIALHELPER\0DESKTOP_TRAMPOLINE_TOKEN=secret-token\0password=hunter2\n\0";
    let command = parse(request).unwrap().into_command().unwrap();
    let debug = format!("{command:?}");
    assert!(!debug.contains("hunter2"));
    assert!(!debug.contains("secret-token"));
}
