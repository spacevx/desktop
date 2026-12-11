use desktop_models::{Repository, Trailer};

use crate::{Git, GitCommand, GitError, config::ConfigScope, config::get_config_value};

const SEPARATORS_CONFIG_KEY: &str = "trailer.separators";
const DEFAULT_SEPARATORS: &str = ":";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TrailerFolding {
    Preserve,
    Unfold,
}

pub fn parse_raw_unfolded_trailers(trailers: &str, separators: &str) -> Vec<Trailer> {
    trailers
        .split('\n')
        .filter_map(|line| parse_single_unfolded_trailer(line, separators))
        .collect()
}

pub fn parse_single_unfolded_trailer(line: &str, separators: &str) -> Option<Trailer> {
    separators.chars().find_map(|separator| {
        let (token, value) = line.split_once(separator)?;
        (!token.is_empty()).then(|| Trailer {
            token: token.trim().to_owned(),
            value: value.trim().to_owned(),
        })
    })
}

pub async fn get_trailer_separator_characters(
    git: &Git,
    repository: &Repository,
) -> Result<String, GitError> {
    let scope = ConfigScope::Repository(repository);
    let separators = get_config_value(git, scope, SEPARATORS_CONFIG_KEY).await?;
    Ok(separators
        .filter(|separators| !separators.is_empty())
        .unwrap_or_else(|| DEFAULT_SEPARATORS.to_owned()))
}

pub async fn parse_trailers(
    git: &Git,
    repository: &Repository,
    commit_message: &str,
) -> Result<Vec<Trailer>, GitError> {
    let command = GitCommand::new("parseTrailers", &repository.path)
        .args(["interpret-trailers", "--parse"])
        .stdin(commit_message);
    let output = git.run(command).await?;
    let trailers = output.stdout_text();
    if trailers.is_empty() {
        return Ok(Vec::new());
    }
    let separators = get_trailer_separator_characters(git, repository).await?;
    Ok(parse_raw_unfolded_trailers(&trailers, &separators))
}

pub async fn merge_trailers(
    git: &Git,
    repository: &Repository,
    commit_message: &str,
    trailers: &[Trailer],
    folding: TrailerFolding,
) -> Result<String, GitError> {
    let mut command = GitCommand::new("mergeTrailers", &repository.path)
        .args(["interpret-trailers", "--no-divider"]);
    match folding {
        TrailerFolding::Preserve => {}
        TrailerFolding::Unfold => command = command.arg("--unfold"),
    }
    for trailer in trailers {
        command = command
            .arg("--trailer")
            .arg(format!("{}={}", trailer.token, trailer.value));
    }
    let output = git.run(command.stdin(commit_message)).await?;
    Ok(output.stdout_text().into_owned())
}

#[cfg(test)]
mod tests {
    use desktop_models::Trailer;

    use super::{
        TrailerFolding, get_trailer_separator_characters, merge_trailers,
        parse_raw_unfolded_trailers, parse_single_unfolded_trailer, parse_trailers,
    };
    use crate::test_support::{block_on, empty_repository, git};

    fn trailer(token: &str, value: &str) -> Trailer {
        Trailer {
            token: token.to_owned(),
            value: value.to_owned(),
        }
    }

    #[test]
    fn parses_one_trailer_per_line() {
        let raw = "Signed-off-by: Mona <mona@github.com>\n\nCo-Authored-By:  Hubot <hubot@github.com> \nnot a trailer\n";
        assert_eq!(
            parse_raw_unfolded_trailers(raw, ":"),
            [
                trailer("Signed-off-by", "Mona <mona@github.com>"),
                trailer("Co-Authored-By", "Hubot <hubot@github.com>"),
            ]
        );
    }

    #[test]
    fn tries_each_separator_and_ignores_a_leading_one() {
        assert_eq!(
            parse_single_unfolded_trailer("Fixes #12", ":#"),
            Some(trailer("Fixes", "12"))
        );
        assert_eq!(
            parse_single_unfolded_trailer(":key=value", ":="),
            Some(trailer(":key", "value"))
        );
        assert_eq!(parse_single_unfolded_trailer(": value", ":"), None);
        assert_eq!(parse_single_unfolded_trailer("no separator", ":"), None);
    }

    #[test]
    fn reads_the_configured_separators() {
        let repository = empty_repository();
        let git = git();
        let separators = get_trailer_separator_characters(&git, &repository.repository);
        assert_eq!(block_on(separators).unwrap(), ":");
        repository.git(&["config", "trailer.separators", ":#"]);
        let separators = get_trailer_separator_characters(&git, &repository.repository);
        assert_eq!(block_on(separators).unwrap(), ":#");
    }

    #[test]
    fn parses_the_trailers_of_a_commit_message() {
        let repository = empty_repository();
        let message = "Summary\n\nBody\n\nCo-Authored-By: Hubot <hubot@github.com>\nSigned-off-by: Mona\n  <mona@github.com>\n";
        let trailers = block_on(parse_trailers(&git(), &repository.repository, message)).unwrap();
        assert_eq!(
            trailers,
            [
                trailer("Co-Authored-By", "Hubot <hubot@github.com>"),
                trailer("Signed-off-by", "Mona <mona@github.com>"),
            ]
        );
        let none = block_on(parse_trailers(&git(), &repository.repository, "Summary\n")).unwrap();
        assert_eq!(none, []);
    }

    #[test]
    fn merges_trailers_into_a_commit_message() {
        let repository = empty_repository();
        let trailers = [trailer("Co-Authored-By", "Hubot <hubot@github.com>")];
        let merged = block_on(merge_trailers(
            &git(),
            &repository.repository,
            "Summary\n\nBody\n",
            &trailers,
            TrailerFolding::Preserve,
        ));
        assert_eq!(
            merged.unwrap(),
            "Summary\n\nBody\n\nCo-Authored-By: Hubot <hubot@github.com>\n"
        );
    }

    #[test]
    fn unfolds_existing_trailers_when_asked() {
        let repository = empty_repository();
        let message = "Summary\n\nSigned-off-by: Mona\n  <mona@github.com>\n";
        let merged = block_on(merge_trailers(
            &git(),
            &repository.repository,
            message,
            &[],
            TrailerFolding::Unfold,
        ));
        assert_eq!(
            merged.unwrap(),
            "Summary\n\nSigned-off-by: Mona <mona@github.com>\n"
        );
    }
}
