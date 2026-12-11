use std::{collections::BTreeMap, mem};

use super::{
    command::{TrampolineCommand, TrampolineCommandIdentifier},
    error::TrampolineRequestError,
};

pub(crate) const IDENTIFIER_VARIABLE: &str = "DESKTOP_TRAMPOLINE_IDENTIFIER";
pub(crate) const TOKEN_VARIABLE: &str = "DESKTOP_TRAMPOLINE_TOKEN";
const SEPARATOR: u8 = 0;
const DEFAULT_MAX_PARAMETERS: usize = 64;
const DEFAULT_MAX_ENVIRONMENT_VARIABLES: usize = 16;
const DEFAULT_MAX_REQUEST_BYTES: usize = 64 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TrampolineLimits {
    pub max_parameters: usize,
    pub max_environment_variables: usize,
    pub max_request_bytes: usize,
}

impl Default for TrampolineLimits {
    fn default() -> Self {
        Self {
            max_parameters: DEFAULT_MAX_PARAMETERS,
            max_environment_variables: DEFAULT_MAX_ENVIRONMENT_VARIABLES,
            max_request_bytes: DEFAULT_MAX_REQUEST_BYTES,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    ParameterCount,
    Parameters,
    EnvironmentVariablesCount,
    EnvironmentVariables,
    Stdin,
    Finished,
}

#[derive(Debug)]
pub struct TrampolineCommandParser {
    limits: TrampolineLimits,
    state: State,
    parameter_count: usize,
    parameters: Vec<String>,
    environment_variable_count: usize,
    received_environment_variables: usize,
    environment_variables: BTreeMap<String, String>,
    stdin: String,
    pending: Vec<u8>,
    received_bytes: usize,
}

impl Default for TrampolineCommandParser {
    fn default() -> Self {
        Self::new(TrampolineLimits::default())
    }
}

fn parse_count(
    value: &str,
    maximum: usize,
    invalid: TrampolineRequestError,
) -> Result<usize, TrampolineRequestError> {
    let count: usize = value.parse().map_err(|_| invalid)?;
    if count > maximum {
        return Err(TrampolineRequestError::TooManyValues);
    }
    Ok(count)
}

impl TrampolineCommandParser {
    pub const fn new(limits: TrampolineLimits) -> Self {
        Self {
            limits,
            state: State::ParameterCount,
            parameter_count: 0,
            parameters: Vec::new(),
            environment_variable_count: 0,
            received_environment_variables: 0,
            environment_variables: BTreeMap::new(),
            stdin: String::new(),
            pending: Vec::new(),
            received_bytes: 0,
        }
    }

    pub fn has_finished(&self) -> bool {
        self.state == State::Finished
    }

    pub fn push_bytes(&mut self, chunk: &[u8]) -> Result<(), TrampolineRequestError> {
        self.received_bytes = self.received_bytes.saturating_add(chunk.len());
        if self.received_bytes > self.limits.max_request_bytes {
            return Err(TrampolineRequestError::TooLarge);
        }
        for piece in chunk.split_inclusive(|byte| *byte == SEPARATOR) {
            if let Some((&SEPARATOR, value)) = piece.split_last() {
                self.pending.extend_from_slice(value);
                let bytes = mem::take(&mut self.pending);
                self.process_value(&String::from_utf8_lossy(&bytes))?;
            } else {
                self.pending.extend_from_slice(piece);
            }
        }
        Ok(())
    }

    pub fn process_value(&mut self, value: &str) -> Result<(), TrampolineRequestError> {
        match self.state {
            State::ParameterCount => {
                self.parameter_count = parse_count(
                    value,
                    self.limits.max_parameters,
                    TrampolineRequestError::InvalidParameterCount,
                )?;
                self.state = if self.parameter_count > 0 {
                    State::Parameters
                } else {
                    State::EnvironmentVariablesCount
                };
            }
            State::Parameters => {
                self.parameters.push(value.to_owned());
                if self.parameters.len() == self.parameter_count {
                    self.state = State::EnvironmentVariablesCount;
                }
            }
            State::EnvironmentVariablesCount => {
                self.environment_variable_count = parse_count(
                    value,
                    self.limits.max_environment_variables,
                    TrampolineRequestError::InvalidEnvironmentVariableCount,
                )?;
                self.state = if self.environment_variable_count > 0 {
                    State::EnvironmentVariables
                } else {
                    State::Stdin
                };
            }
            State::EnvironmentVariables => self.process_environment_variable(value)?,
            State::Stdin => {
                value.clone_into(&mut self.stdin);
                self.state = State::Finished;
            }
            State::Finished => return Err(TrampolineRequestError::AlreadyFinished),
        }
        Ok(())
    }

    fn process_environment_variable(&mut self, value: &str) -> Result<(), TrampolineRequestError> {
        let (key, value) = value
            .split_once('=')
            .filter(|(key, _)| !key.is_empty())
            .ok_or(TrampolineRequestError::MalformedEnvironmentVariable)?;
        self.environment_variables
            .insert(key.to_owned(), value.to_owned());
        self.received_environment_variables += 1;
        if self.received_environment_variables == self.environment_variable_count {
            self.state = State::Stdin;
        }
        Ok(())
    }

    pub fn into_command(mut self) -> Result<TrampolineCommand, TrampolineRequestError> {
        if !self.has_finished() {
            return Err(TrampolineRequestError::Unfinished);
        }
        let identifier = self
            .environment_variables
            .get(IDENTIFIER_VARIABLE)
            .ok_or(TrampolineRequestError::MissingIdentifier)?;
        let identifier = TrampolineCommandIdentifier::parse(identifier)
            .ok_or(TrampolineRequestError::UnsupportedIdentifier)?;
        let token = self
            .environment_variables
            .get(TOKEN_VARIABLE)
            .cloned()
            .ok_or(TrampolineRequestError::MissingToken)?;
        Ok(TrampolineCommand {
            identifier,
            token,
            parameters: mem::take(&mut self.parameters),
            environment_variables: mem::take(&mut self.environment_variables),
            stdin: mem::take(&mut self.stdin),
        })
    }
}

#[cfg(test)]
mod tests;
