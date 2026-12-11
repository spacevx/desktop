use desktop_models::BranchName;

use crate::{ConfigScope, Git, GitError, get_config_value, set_config_value};

const DEFAULT_BRANCH_IN_DESKTOP: &str = "main";
const DEFAULT_BRANCH_SETTING_NAME: &str = "init.defaultBranch";

pub async fn get_default_branch(git: &Git) -> Result<BranchName, GitError> {
    let configured =
        get_config_value(git, ConfigScope::Global, DEFAULT_BRANCH_SETTING_NAME).await?;
    let name = configured.as_deref().unwrap_or(DEFAULT_BRANCH_IN_DESKTOP);
    Ok(BranchName::new(name)?)
}

pub async fn set_default_branch(git: &Git, branch_name: &BranchName) -> Result<(), GitError> {
    set_config_value(
        git,
        ConfigScope::Global,
        DEFAULT_BRANCH_SETTING_NAME,
        branch_name.as_str(),
    )
    .await
}

#[cfg(test)]
mod tests {
    use desktop_models::BranchName;

    use super::{get_default_branch, set_default_branch};
    use crate::test_support::{block_on, git_with_global_config};

    #[test]
    fn falls_back_to_main_when_nothing_is_configured() {
        let (git, _home) = git_with_global_config("");
        let branch = block_on(get_default_branch(&git)).unwrap();
        assert_eq!(branch.as_str(), "main");
    }

    #[test]
    fn reads_the_configured_default_branch() {
        let (git, _home) = git_with_global_config("[init]\n\tdefaultBranch = trunk\n");
        let branch = block_on(get_default_branch(&git)).unwrap();
        assert_eq!(branch.as_str(), "trunk");
    }

    #[test]
    fn stores_the_default_branch_in_the_global_configuration() {
        let (git, _home) = git_with_global_config("");
        let branch = BranchName::new("development").unwrap();
        block_on(set_default_branch(&git, &branch)).unwrap();
        assert_eq!(block_on(get_default_branch(&git)).unwrap(), branch);
    }

    #[test]
    fn keeps_a_configured_name_that_reads_as_an_option() {
        let (git, _home) = git_with_global_config("[init]\n\tdefaultBranch = --orphan\n");
        let branch = block_on(get_default_branch(&git)).unwrap();
        assert_eq!(branch.as_str(), "--orphan");
    }
}
