use desktop_models::Repository;

use crate::{Git, GitCommand, GitError};

const MISSING_REF_EXIT_CODE: i32 = 1;
const INVALID_REF_EXIT_CODE: i32 = 128;

pub fn format_as_local_ref(name: &str) -> String {
    if name.starts_with("heads/") {
        format!("refs/{name}")
    } else if name.starts_with("refs/heads/") {
        name.to_owned()
    } else {
        format!("refs/heads/{name}")
    }
}

pub async fn get_symbolic_ref(
    git: &Git,
    repository: &Repository,
    reference: &str,
) -> Result<Option<String>, GitError> {
    let command = GitCommand::new("getSymbolicRef", &repository.path)
        .args(["symbolic-ref", "-q", reference])
        .success_exit_codes(&[0, MISSING_REF_EXIT_CODE, INVALID_REF_EXIT_CODE]);
    let output = git.run(command).await?;
    Ok((output.exit_code == 0).then(|| output.stdout_text().trim().to_owned()))
}

#[cfg(test)]
mod tests {
    use super::{format_as_local_ref, get_symbolic_ref};
    use crate::test_support::{block_on, empty_repository, git};

    #[test]
    fn formats_local_refs() {
        assert_eq!(format_as_local_ref("master"), "refs/heads/master");
        assert_eq!(
            format_as_local_ref("heads/something-important"),
            "refs/heads/something-important"
        );
        assert_eq!(
            format_as_local_ref("Microsoft/master"),
            "refs/heads/Microsoft/master"
        );
        assert_eq!(format_as_local_ref("refs/heads/main"), "refs/heads/main");
    }

    #[test]
    fn resolves_a_valid_symbolic_ref() {
        let repository = empty_repository();
        let reference = block_on(get_symbolic_ref(&git(), &repository.repository, "HEAD"));
        assert_eq!(reference.unwrap().as_deref(), Some("refs/heads/master"));
    }

    #[test]
    fn does_not_resolve_a_missing_ref() {
        let repository = empty_repository();
        let reference = block_on(get_symbolic_ref(&git(), &repository.repository, "FOO"));
        assert_eq!(reference.unwrap(), None);
    }
}
