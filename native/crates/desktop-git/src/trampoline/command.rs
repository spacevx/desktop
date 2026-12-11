use std::{collections::BTreeMap, fmt};

use crate::BoxFuture;

const ASKPASS: &str = "ASKPASS";
const CREDENTIAL_HELPER: &str = "CREDENTIALHELPER";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TrampolineCommandIdentifier {
    Askpass,
    CredentialHelper,
}

impl TrampolineCommandIdentifier {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Askpass => ASKPASS,
            Self::CredentialHelper => CREDENTIAL_HELPER,
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        [Self::Askpass, Self::CredentialHelper]
            .into_iter()
            .find(|identifier| identifier.as_str() == value)
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct TrampolineCommand {
    pub identifier: TrampolineCommandIdentifier,
    pub token: String,
    pub parameters: Vec<String>,
    pub environment_variables: BTreeMap<String, String>,
    pub stdin: String,
}

impl fmt::Debug for TrampolineCommand {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("TrampolineCommand")
            .field("identifier", &self.identifier)
            .field("parameter_count", &self.parameters.len())
            .field("stdin_length", &self.stdin.len())
            .finish_non_exhaustive()
    }
}

pub trait TrampolineCommandHandler: Send + Sync {
    fn handle<'a>(&'a self, command: &'a TrampolineCommand) -> BoxFuture<'a, Option<String>>;
}
