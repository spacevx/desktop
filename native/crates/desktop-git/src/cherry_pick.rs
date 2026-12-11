use desktop_models::Repository;

use crate::git_dir;

const CHERRY_PICK_HEAD: &str = "CHERRY_PICK_HEAD";

pub async fn is_cherry_pick_head_found(repository: &Repository) -> bool {
    git_dir::contains(repository, CHERRY_PICK_HEAD).await
}

#[cfg(test)]
mod tests {
    use super::is_cherry_pick_head_found;
    use crate::test_support::{block_on, empty_repository};

    #[test]
    fn finds_the_head_of_a_stopped_cherry_pick() {
        let repository = empty_repository();
        repository.write("foo", "base\n");
        repository.commit_all("base");
        repository.git(&["checkout", "-b", "other-branch"]);
        repository.write("foo", "theirs\n");
        repository.commit_all("theirs");
        repository.git(&["checkout", "master"]);
        repository.write("foo", "ours\n");
        repository.commit_all("ours");
        assert!(!block_on(is_cherry_pick_head_found(&repository.repository)));

        repository.git_allowing(&["cherry-pick", "other-branch"], &[1]);
        assert!(block_on(is_cherry_pick_head_found(&repository.repository)));

        repository.git(&["cherry-pick", "--abort"]);
        assert!(!block_on(is_cherry_pick_head_found(&repository.repository)));
    }
}
