use desktop_models::Repository;

use crate::{Git, GitCommand, GitError};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RefUpdate<'a> {
    pub reference: &'a str,
    pub old_value: &'a str,
    pub new_value: &'a str,
    pub reason: &'a str,
}

pub async fn update_ref(
    git: &Git,
    repository: &Repository,
    update: RefUpdate<'_>,
) -> Result<(), GitError> {
    let command = GitCommand::new("updateRef", &repository.path).args([
        "update-ref",
        update.reference,
        update.new_value,
        update.old_value,
        "-m",
        update.reason,
    ]);
    git.run(command).await.map(drop)
}

pub async fn delete_ref(
    git: &Git,
    repository: &Repository,
    reference: &str,
    reason: Option<&str>,
) -> Result<(), GitError> {
    let mut command =
        GitCommand::new("deleteRef", &repository.path).args(["update-ref", "-d", reference]);
    if let Some(reason) = reason {
        command = command.args(["-m", reason]);
    }
    git.run(command).await.map(drop)
}

#[cfg(test)]
mod tests {
    use super::{RefUpdate, delete_ref, update_ref};
    use crate::test_support::{TestRepository, block_on, empty_repository, git};

    const TOPIC: &str = "refs/heads/topic";

    fn repository_with_two_commits() -> (TestRepository, String, String) {
        let repository = empty_repository();
        repository.write("file.txt", "first\n");
        repository.commit_all("first");
        let first = resolve(&repository, "HEAD");
        repository.write("file.txt", "second\n");
        repository.commit_all("second");
        let second = resolve(&repository, "HEAD");
        repository.git(&["update-ref", TOPIC, &first]);
        (repository, first, second)
    }

    fn resolve(repository: &TestRepository, revision: &str) -> String {
        let output = repository.git(&["rev-parse", "--verify", revision]);
        output.stdout_text().trim().to_owned()
    }

    #[test]
    fn moves_a_ref_that_still_has_the_expected_value() {
        let (repository, first, second) = repository_with_two_commits();
        let update = RefUpdate {
            reference: TOPIC,
            old_value: &first,
            new_value: &second,
            reason: "test: move topic",
        };
        block_on(update_ref(&git(), &repository.repository, update)).unwrap();
        assert_eq!(resolve(&repository, TOPIC), second);
        let reflog = repository.git(&["reflog", "show", "--format=%gs", TOPIC]);
        assert_eq!(reflog.stdout_text().trim(), "test: move topic");
    }

    #[test]
    fn leaves_a_ref_whose_value_changed_untouched() {
        let (repository, first, second) = repository_with_two_commits();
        let update = RefUpdate {
            reference: TOPIC,
            old_value: &second,
            new_value: &second,
            reason: "test: stale update",
        };
        let result = block_on(update_ref(&git(), &repository.repository, update));
        assert!(result.is_err());
        assert_eq!(resolve(&repository, TOPIC), first);
    }

    #[test]
    fn deletes_a_ref() {
        let (repository, _, _) = repository_with_two_commits();
        block_on(delete_ref(&git(), &repository.repository, TOPIC, None)).unwrap();
        let branches = repository.git(&["for-each-ref", "refs/heads"]);
        assert!(!branches.stdout_text().contains(TOPIC));
    }

    #[test]
    fn deletes_head_with_a_reason() {
        let (repository, _, _) = repository_with_two_commits();
        let reason = Some("Reverting first commit");
        block_on(delete_ref(&git(), &repository.repository, "HEAD", reason)).unwrap();
        let head = repository.git(&["symbolic-ref", "HEAD"]);
        assert_eq!(head.stdout_text().trim(), "refs/heads/master");
        let branches = repository.git(&["for-each-ref", "refs/heads/master"]);
        assert_eq!(branches.stdout_text(), "");
    }
}
