use desktop_models::Repository;

use crate::{Git, GitCommand, GitError};

const PATH_SEPARATOR: &str = "\0";
const SUCCESS_EXIT_CODES: [i32; 2] = [0, 1];

pub async fn checkout_index(
    git: &Git,
    repository: &Repository,
    paths: &[&str],
) -> Result<(), GitError> {
    if paths.is_empty() {
        return Ok(());
    }
    let command = GitCommand::new("checkoutIndex", &repository.path)
        .args(["checkout-index", "-f", "-u", "-q", "--stdin", "-z"])
        .success_exit_codes(&SUCCESS_EXIT_CODES)
        .stdin(paths.join(PATH_SEPARATOR));
    git.run(command).await.map(drop)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::checkout_index;
    use crate::test_support::{block_on, empty_repository, git};

    #[test]
    fn restores_the_requested_files_from_the_index() {
        let repository = empty_repository();
        repository.make_commit(&[("a.txt", Some("a\n")), ("b c.txt", Some("b\n"))], "first");
        repository.write("a.txt", "changed\n");
        fs::remove_file(repository.path().join("b c.txt")).unwrap();
        repository.write("untouched.txt", "new\n");

        block_on(checkout_index(
            &git(),
            &repository.repository,
            &["a.txt", "b c.txt"],
        ))
        .unwrap();

        assert_eq!(repository.status_entries(), ["?? untouched.txt"]);
        let restored = fs::read_to_string(repository.path().join("a.txt")).unwrap();
        assert_eq!(restored.trim_end(), "a");
    }

    #[test]
    fn ignores_paths_that_are_not_in_the_index() {
        let repository = empty_repository();
        repository.make_commit(&[("a.txt", Some("a\n"))], "first");
        repository.write("new.txt", "new\n");

        block_on(checkout_index(&git(), &repository.repository, &["new.txt"])).unwrap();
        block_on(checkout_index(&git(), &repository.repository, &[])).unwrap();

        assert_eq!(repository.status_entries(), ["?? new.txt"]);
    }
}
