use std::path::Path;

use desktop_models::Repository;

use crate::{Git, GitCommand, GitError, git_dir};

const UNPARSEABLE_EXIT_CODE: i32 = 128;
const SUBMODULES_FILE: &str = ".gitmodules";
const MODULES_DIRECTORY: &str = "modules";
const GIT_DIRECTORY: &str = ".git";
const COMMON_DIRECTORY_FILE: &str = "commondir";

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct SubmoduleEntry {
    pub sha: String,
    pub path: String,
    pub describe: String,
}

pub(super) fn parse_submodule_status(stdout: &str) -> Vec<SubmoduleEntry> {
    stdout.lines().filter_map(parse_status_line).collect()
}

fn parse_status_line(line: &str) -> Option<SubmoduleEntry> {
    let mut characters = line.chars();
    characters.next()?;
    let rest = characters.as_str();
    let (sha, rest) = rest.split_once(' ')?;
    let rest = rest.strip_suffix(')')?;
    let (path, describe) = rest.rsplit_once(" (")?;
    let is_valid = !sha.is_empty() && !path.is_empty() && !describe.is_empty();
    is_valid.then(|| SubmoduleEntry {
        sha: sha.to_owned(),
        path: path.to_owned(),
        describe: describe.to_owned(),
    })
}

async fn exists(path: impl AsRef<Path>) -> bool {
    async_fs::metadata(path).await.is_ok()
}

async fn has_common_modules_directory(repository: &Repository) -> bool {
    let Ok(common) = git_dir::read_text(repository, COMMON_DIRECTORY_FILE).await else {
        return false;
    };
    let common = common.trim_end_matches(['\r', '\n']);
    if common.is_empty() {
        return false;
    }
    let directory = repository.resolved_git_dir().join(common);
    exists(directory.join(MODULES_DIRECTORY)).await
}

async fn may_have_submodules(repository: &Repository) -> bool {
    let root = repository.path.as_path();
    exists(root.join(SUBMODULES_FILE)).await
        || exists(root.join(GIT_DIRECTORY).join(MODULES_DIRECTORY)).await
        || has_common_modules_directory(repository).await
}

pub async fn list_submodules(
    git: &Git,
    repository: &Repository,
) -> Result<Vec<SubmoduleEntry>, GitError> {
    if !may_have_submodules(repository).await {
        return Ok(Vec::new());
    }
    let command = GitCommand::new("listSubmodules", &repository.path)
        .args(["submodule", "status", "--"])
        .success_exit_codes(&[0, UNPARSEABLE_EXIT_CODE]);
    let output = git.run(command).await?;
    if output.exit_code == UNPARSEABLE_EXIT_CODE {
        return Ok(Vec::new());
    }
    Ok(parse_submodule_status(&output.stdout_text()))
}

pub async fn reset_submodule_paths(
    git: &Git,
    repository: &Repository,
    paths: &[&str],
) -> Result<(), GitError> {
    if paths.is_empty() {
        return Ok(());
    }
    let command = GitCommand::new("updateSubmodule", &repository.path)
        .args([
            "--literal-pathspecs",
            "submodule",
            "update",
            "--recursive",
            "--force",
            "--",
        ])
        .args(paths);
    git.run(command).await.map(drop)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::{SubmoduleEntry, list_submodules, parse_submodule_status, reset_submodule_paths};
    use crate::test_support::{
        block_on, empty_repository, git, repository_with_uninitialized_submodule,
    };

    #[test]
    fn parses_initialized_submodules_and_skips_the_others() {
        let stdout = concat!(
            " 1eaabe34fc6f486367a176207420378f587d3b48 git (v2.16.0-rc0)\n",
            "+c59617b65080863c4ca72c1f191fa1b423b92223 sub dir (heads/main (x))\n",
            "-7ef817d439471ceb56d3c9c2935dd53b58ecddd6 uninitialized\n",
        );
        assert_eq!(
            parse_submodule_status(stdout),
            [
                SubmoduleEntry {
                    sha: "1eaabe34fc6f486367a176207420378f587d3b48".to_owned(),
                    path: "git".to_owned(),
                    describe: "v2.16.0-rc0".to_owned(),
                },
                SubmoduleEntry {
                    sha: "c59617b65080863c4ca72c1f191fa1b423b92223".to_owned(),
                    path: "sub dir (heads/main".to_owned(),
                    describe: "x)".to_owned(),
                },
            ]
        );
    }

    #[test]
    fn a_repository_without_submodules_lists_none() {
        let repository = empty_repository();
        repository.make_commit(&[("a", Some("a\n"))], "first");
        let listed = block_on(list_submodules(&git(), &repository.repository)).unwrap();
        assert_eq!(listed.len(), 0);
    }

    #[test]
    fn lists_and_resets_a_checked_out_submodule() {
        let (repository, _submodule) = repository_with_uninitialized_submodule();
        repository.git(&["checkout", "branch-with-submodule"]);
        repository.git(&[
            "-c",
            "protocol.file.allow=always",
            "submodule",
            "update",
            "--init",
        ]);

        let listed = block_on(list_submodules(&git(), &repository.repository)).unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed.first().unwrap().path, "test-submodule");

        let inner = repository.path().join("test-submodule");
        fs::write(inner.join("good-file"), "changed").unwrap();
        block_on(reset_submodule_paths(
            &git(),
            &repository.repository,
            &["test-submodule"],
        ))
        .unwrap();
        assert_eq!(
            fs::read_to_string(inner.join("good-file")).unwrap(),
            "is great"
        );
    }
}
