use crate::{AccountIdentity, BranchName};

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct CloneOptions {
    pub branch: Option<BranchName>,
    pub default_branch: Option<BranchName>,
    pub fallback_account: Option<AccountIdentity>,
}
