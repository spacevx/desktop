use desktop_models::{CommitContext, Repository};

use crate::{Git, GitError, TrailerFolding, merge_trailers};

pub async fn format_commit_message(
    git: &Git,
    repository: &Repository,
    context: &CommitContext,
) -> Result<String, GitError> {
    let description = context.description.as_deref().unwrap_or_default();
    let draft = format!("{}\n\n{description}\n", context.summary);
    let message = format!("{}\n", draft.trim_end());
    if context.trailers.is_empty() {
        return Ok(message);
    }
    let folding = TrailerFolding::Preserve;
    merge_trailers(git, repository, &message, &context.trailers, folding).await
}

#[cfg(test)]
mod tests {
    use desktop_models::{CommitContext, Trailer};

    use super::format_commit_message;
    use crate::test_support::{block_on, empty_repository, git};

    const CO_AUTHOR: &str = "Co-Authored-By: Markus Olsson <niik@github.com>\n";
    const SIGN_OFF: &str = "Signed-Off-By: nerdneha <nerdneha@github.com>\n";

    fn trailer(token: &str, value: &str) -> Trailer {
        Trailer {
            token: token.to_owned(),
            value: value.to_owned(),
        }
    }

    fn sign_off() -> Trailer {
        trailer("Signed-Off-By", "nerdneha <nerdneha@github.com>")
    }

    fn both_trailers() -> Vec<Trailer> {
        vec![
            trailer("Co-Authored-By", "Markus Olsson <niik@github.com>"),
            sign_off(),
        ]
    }

    fn format(summary: &str, description: Option<&str>, trailers: Vec<Trailer>) -> String {
        let repository = empty_repository();
        let context = CommitContext {
            summary: summary.to_owned(),
            description: description.map(str::to_owned),
            is_amend: false,
            trailers,
        };
        block_on(format_commit_message(
            &git(),
            &repository.repository,
            &context,
        ))
        .unwrap()
    }

    #[test]
    fn always_adds_a_trailing_newline() {
        assert_eq!(format("test", None, Vec::new()), "test\n");
        assert_eq!(format("test", Some("test"), Vec::new()), "test\n\ntest\n");
    }

    #[test]
    fn omits_an_empty_description() {
        assert_eq!(format("test", Some(""), Vec::new()), "test\n");
    }

    #[test]
    fn adds_two_newlines_between_summary_and_description() {
        assert_eq!(format("foo", Some("bar"), Vec::new()), "foo\n\nbar\n");
    }

    #[test]
    fn appends_trailers_to_a_summary_only_message() {
        assert_eq!(
            format("foo", None, both_trailers()),
            format!("foo\n\n{CO_AUTHOR}{SIGN_OFF}")
        );
    }

    #[test]
    fn appends_trailers_to_a_regular_message() {
        assert_eq!(
            format("foo", Some("bar"), both_trailers()),
            format!("foo\n\nbar\n\n{CO_AUTHOR}{SIGN_OFF}")
        );
    }

    #[test]
    fn merges_duplicate_trailers() {
        let description = "Co-Authored-By: Markus Olsson <niik@github.com>";
        assert_eq!(
            format("foo", Some(description), both_trailers()),
            format!("foo\n\n{CO_AUTHOR}{SIGN_OFF}")
        );
    }

    #[test]
    fn fixes_up_malformed_trailers_when_trailers_are_given() {
        let description = "Co-Authored-By:Markus Olsson <niik@github.com>";
        assert_eq!(
            format("foo", Some(description), vec![sign_off()]),
            format!("foo\n\n{CO_AUTHOR}{SIGN_OFF}")
        );
    }

    #[test]
    fn does_not_treat_a_divider_as_the_end_of_the_message() {
        let description = "hello\n---\nworld\n\nCo-Authored-By: Markus Olsson <niik@github.com>";
        assert_eq!(
            format("foo", Some(description), vec![sign_off()]),
            format!("foo\n\nhello\n---\nworld\n\n{CO_AUTHOR}{SIGN_OFF}")
        );
    }
}
