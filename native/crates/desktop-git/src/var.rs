use desktop_models::{CommitIdentity, Repository};

use crate::{Git, GitCommand, GitError};

const MISSING_IDENTITY_EXIT_CODE: i32 = 128;

pub async fn get_author_identity(
    git: &Git,
    repository: &Repository,
) -> Result<Option<CommitIdentity>, GitError> {
    let command = GitCommand::new("getAuthorIdentity", &repository.path)
        .args(["var", "GIT_AUTHOR_IDENT"])
        .success_exit_codes(&[0, MISSING_IDENTITY_EXIT_CODE]);
    let output = git.run(command).await?;
    if output.exit_code != 0 {
        return Ok(None);
    }
    Ok(CommitIdentity::parse(output.stdout_text().trim_end()).ok())
}

#[cfg(test)]
mod tests {
    use super::get_author_identity;
    use crate::test_support::{block_on, empty_repository, git};

    #[test]
    fn reads_the_author_git_would_use() {
        let repository = empty_repository();

        let identity = block_on(get_author_identity(&git(), &repository.repository))
            .unwrap()
            .unwrap();

        assert_eq!(identity.name, "Joe Bloggs");
        assert_eq!(identity.email, "joe.bloggs@somewhere.com");
    }
}
