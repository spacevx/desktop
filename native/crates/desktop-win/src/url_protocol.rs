use std::path::Path;

use thiserror::Error;
use windows_registry::CURRENT_USER;

const CLASSES_KEY: &str = r"Software\Classes";
const COMMAND_KEY: &str = r"shell\open\command";
const URL_PROTOCOL_VALUE: &str = "URL Protocol";
const DEFAULT_VALUE: &str = "";

#[derive(Debug, Error)]
pub enum UrlProtocolError {
    #[error("cannot register the {protocol} protocol: {source}")]
    Registry {
        protocol: String,
        source: windows_core::Error,
    },
}

pub fn protocol_command(executable: &Path, arguments: &[&str]) -> String {
    std::iter::once(executable.display().to_string())
        .chain(arguments.iter().map(|argument| (*argument).to_owned()))
        .chain(std::iter::once("%1".to_owned()))
        .map(|part| format!("\"{part}\""))
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn register_url_protocol(
    protocol: &str,
    executable: &Path,
    arguments: &[&str],
) -> Result<(), UrlProtocolError> {
    let failed = |source| UrlProtocolError::Registry {
        protocol: protocol.to_owned(),
        source,
    };
    let key = CURRENT_USER
        .create(format!(r"{CLASSES_KEY}\{protocol}"))
        .map_err(failed)?;
    key.set_string(DEFAULT_VALUE, format!("URL:{protocol}"))
        .map_err(failed)?;
    key.set_string(URL_PROTOCOL_VALUE, "").map_err(failed)?;
    key.create(COMMAND_KEY)
        .and_then(|command| {
            command.set_string(DEFAULT_VALUE, protocol_command(executable, arguments))
        })
        .map_err(failed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_the_executable_and_every_argument() {
        assert_eq!(
            protocol_command(
                Path::new(r"C:\Program Files\Desktop\desktop.exe"),
                &["--protocol-launcher"]
            ),
            r#""C:\Program Files\Desktop\desktop.exe" "--protocol-launcher" "%1""#
        );
    }
}
