use std::collections::HashSet;

use desktop_models::{GitAuthor, Repository};

use crate::{Git, GitCommand, GitError};

const FIELD_SEPARATOR: char = '\0';
const FIELDS_PER_COMMIT: usize = 2;

fn parse_history_authors(output: &str) -> Vec<GitAuthor> {
    let fields: Vec<&str> = output.split(FIELD_SEPARATOR).collect();
    let mut seen = HashSet::new();
    fields
        .as_chunks::<FIELDS_PER_COMMIT>()
        .0
        .iter()
        .map(|[name, email]| (name.trim(), email.trim()))
        .filter(|(name, email)| !name.is_empty() && !email.is_empty())
        .filter(|(_, email)| seen.insert(email.to_lowercase()))
        .map(|(name, email)| GitAuthor {
            name: name.to_owned(),
            email: email.to_owned(),
        })
        .collect()
}

pub async fn get_history_authors(
    git: &Git,
    repository: &Repository,
    limit: usize,
) -> Result<Vec<GitAuthor>, GitError> {
    let max_count = format!("--max-count={limit}");
    let command = GitCommand::new("getHistoryAuthors", &repository.path).args([
        "log",
        "--format=%aN%x00%aE",
        "-z",
        max_count.as_str(),
        "HEAD",
        "--",
    ]);
    let output = git.run(command).await?;
    Ok(parse_history_authors(&output.stdout_text()))
}

#[cfg(test)]
mod tests {
    use desktop_models::GitAuthor;

    use super::{get_history_authors, parse_history_authors};
    use crate::test_support::{block_on, empty_repository, git};

    fn author(name: &str, email: &str) -> GitAuthor {
        GitAuthor {
            name: name.to_owned(),
            email: email.to_owned(),
        }
    }

    #[test]
    fn parses_pairs_and_keeps_the_first_of_each_email() {
        let output =
            "Hubot\0hubot@github.com\0Mona\0mona@github.com\0Hubot Bot\0HUBOT@github.com\0";
        assert_eq!(
            parse_history_authors(output),
            [
                author("Hubot", "hubot@github.com"),
                author("Mona", "mona@github.com")
            ]
        );
    }

    #[test]
    fn ignores_incomplete_entries() {
        let none: Vec<GitAuthor> = Vec::new();
        assert_eq!(parse_history_authors(""), none);
        assert_eq!(parse_history_authors("Hubot"), none);
        assert_eq!(parse_history_authors("\0\0"), none);
    }

    #[test]
    fn lists_the_authors_of_the_history_newest_first() {
        let repository = empty_repository();
        repository.write("a.txt", "a\n");
        repository.commit_all("First");
        repository.write("b.txt", "b\n");
        repository.git(&["add", "--all"]);
        repository.git(&[
            "commit",
            "--author",
            "Hubot <hubot@users.noreply.github.com>",
            "-m",
            "Second",
        ]);
        repository.write("c.txt", "c\n");
        repository.commit_all("Third");
        let authors = block_on(get_history_authors(&git(), &repository.repository, 100)).unwrap();
        assert_eq!(
            authors,
            [
                author("Joe Bloggs", "joe.bloggs@somewhere.com"),
                author("Hubot", "hubot@users.noreply.github.com"),
            ]
        );
    }
}
