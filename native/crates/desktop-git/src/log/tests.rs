use desktop_models::{Commit, CommitSha};

use super::{LogOptions, get_authors, get_commit, get_commits};
use crate::test_support::{TestRepository, block_on, empty_repository, fixture_repository, git};

fn history(repository: &TestRepository, options: LogOptions<'_>) -> Vec<Commit> {
    block_on(get_commits(&git(), &repository.repository, options)).unwrap()
}

fn head_history(repository: &TestRepository, limit: usize) -> Vec<Commit> {
    let options = LogOptions {
        revision_range: Some("HEAD"),
        limit: Some(limit),
        ..LogOptions::default()
    };
    history(repository, options)
}

fn shas(commits: &[Commit]) -> Vec<&str> {
    commits.iter().map(|commit| commit.sha.as_str()).collect()
}

fn shas_and_summaries(commits: &[Commit]) -> Vec<(&str, &str)> {
    commits
        .iter()
        .map(|commit| (commit.sha.as_str(), commit.summary.as_str()))
        .collect()
}

#[test]
fn loads_history() {
    let repository = fixture_repository("test-repo-with-tags");
    let commits = head_history(&repository, 100);
    assert_eq!(commits.len(), 5);

    let first_commit = commits.last().unwrap();
    assert_eq!(first_commit.summary, "first");
    assert_eq!(
        first_commit.sha.as_str(),
        "7cd6640e5b6ca8dbfd0b33d0281ebe702127079c"
    );
    assert_eq!(first_commit.short_sha, "7cd6640");
}

#[test]
fn handles_a_repository_with_a_head_file_on_disk() {
    let repository = fixture_repository("repository-with-HEAD-file");
    assert_eq!(head_history(&repository, 100).len(), 2);
}

#[test]
fn handles_a_signed_commit_when_signatures_are_shown_by_default() {
    let repository = fixture_repository("just-doing-some-signing");
    repository.git(&["config", "log.showSignature", "true"]);

    let commits = head_history(&repository, 100);

    assert_eq!(commits.len(), 1);
    assert_eq!(
        commits[0].sha.as_str(),
        "415e4987158c49c383ce7114e0ef00ebf4b070c1"
    );
    assert_eq!(commits[0].short_sha, "415e498");
}

#[test]
fn parses_tags() {
    let repository = fixture_repository("test-repo-with-tags");
    let commits = head_history(&repository, 100);
    assert_eq!(commits.len(), 5);

    assert_eq!(commits[0].tags, ["important"]);
    assert_eq!(commits[1].tags, ["tentative", "less-important"]);
    assert_eq!(commits[2].tags.len(), 0);
}

#[test]
fn preserves_revision_inclusion_when_additional_arguments_exclude_remotes() {
    let repository = empty_repository();
    repository.make_commit(&[("file.txt", Some("shared\n"))], "shared");
    repository.git(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
    repository.git(&["update-ref", "refs/remotes/--remote/base", "HEAD"]);
    repository.make_commit(&[("file.txt", Some("first\n"))], "local first");
    let first = repository.head();
    repository.make_commit(&[("file.txt", Some("second\n"))], "local second");
    let second = repository.head();
    repository.git(&["update-ref", "refs/heads/--local", "HEAD"]);

    let exclusions: [&[&str]; 3] = [
        &["--not", "--remotes"],
        &["--not", "--remotes=origin"],
        &["--not", "--remotes=origin", "--not", "--tags"],
    ];
    for revision in ["HEAD", "--local", "--remote/base..HEAD"] {
        for additional_arguments in exclusions {
            let options = LogOptions {
                revision_range: Some(revision),
                additional_arguments,
                ..LogOptions::default()
            };
            let commits = history(&repository, options);
            assert_eq!(
                shas_and_summaries(&commits),
                [
                    (second.as_str(), "local second"),
                    (first.as_str(), "local first"),
                ]
            );
        }
        let options = LogOptions {
            revision_range: Some(revision),
            limit: Some(1),
            skip: Some(1),
            additional_arguments: &["--grep=local", "--not", "--remotes=origin"],
        };
        let paginated = history(&repository, options);
        assert_eq!(shas(&paginated), [first.as_str()]);
    }
}

#[test]
fn reads_leading_dash_refs_and_ranges_while_preserving_filters_and_pagination() {
    let repository = empty_repository();
    repository.make_commit(&[("file.txt", Some("base\n"))], "base");
    let base = repository.head();
    repository.git(&["update-ref", "refs/remotes/--remote/base", &base]);
    repository.make_commit(&[("file.txt", Some("updated\n"))], "matching first");
    let first = repository.head();
    repository.make_commit(&[("other.txt", Some("other\n"))], "matching second");
    let tip = repository.head();
    repository.git(&["update-ref", "refs/remotes/--remote/main", &tip]);

    let options = LogOptions {
        revision_range: Some("--remote/main"),
        ..LogOptions::default()
    };
    let commits = history(&repository, options);
    assert_eq!(
        shas(&commits),
        [tip.as_str(), first.as_str(), base.as_str()]
    );

    let options = LogOptions {
        revision_range: Some("--remote/base..--remote/main"),
        limit: Some(1),
        skip: Some(1),
        additional_arguments: &["--grep=matching"],
    };
    let filtered = history(&repository, options);
    assert_eq!(
        shas_and_summaries(&filtered),
        [(first.as_str(), "matching first")]
    );

    let options = LogOptions {
        revision_range: Some("--remote/main"),
        additional_arguments: &["--grep=absent"],
        ..LogOptions::default()
    };
    assert_eq!(history(&repository, options).len(), 0);
}

#[test]
fn returns_an_empty_history_for_an_unborn_head() {
    let repository = empty_repository();
    assert_eq!(head_history(&repository, 100).len(), 0);
    let commit = block_on(get_commit(&git(), &repository.repository, "HEAD")).unwrap();
    assert_eq!(commit, None);
}

#[test]
fn reads_the_message_identities_parents_and_trailers_of_a_commit() {
    let repository = empty_repository();
    repository.make_commit(&[("file.txt", Some("base\n"))], "base");
    let base = repository.head();
    let message = "Summary\n\nDetails\n\nCo-Authored-By: Hubot <hubot@github.com>\n";
    repository.write("file.txt", "updated\n");
    repository.git(&["commit", "--all", "-m", message]);

    let commit = block_on(get_commit(&git(), &repository.repository, "HEAD"))
        .unwrap()
        .unwrap();

    assert_eq!(commit.sha.as_str(), repository.head());
    assert_eq!(commit.summary, "Summary");
    assert_eq!(
        commit.body,
        "Details\n\nCo-Authored-By: Hubot <hubot@github.com>\n"
    );
    assert_eq!(commit.author.name, "Joe Bloggs");
    assert_eq!(commit.committer.email, "joe.bloggs@somewhere.com");
    assert!(commit.is_authored_by_committer);
    assert_eq!(commit.parent_shas, [CommitSha::new(&base).unwrap()]);
    assert_eq!(commit.trailers.len(), 1);
    assert_eq!(commit.co_authors[0].to_string(), "Hubot <hubot@github.com>");
    assert_eq!(commit.tags.len(), 0);
}

#[test]
fn reads_the_authors_of_the_given_commits_in_order() {
    let repository = empty_repository();
    repository.make_commit(&[("file.txt", Some("first\n"))], "first");
    let first = CommitSha::new(&repository.head()).unwrap();
    repository.write("file.txt", "second\n");
    repository.git(&[
        "commit",
        "--all",
        "--author=Mona Lisa <mona@github.com>",
        "-m",
        "second",
    ]);
    let second = CommitSha::new(&repository.head()).unwrap();

    let authors = block_on(get_authors(
        &git(),
        &repository.repository,
        &[second.clone(), first.clone()],
    ))
    .unwrap();
    let names: Vec<&str> = authors.iter().map(|author| author.name.as_str()).collect();
    assert_eq!(names, ["Mona Lisa", "Joe Bloggs"]);

    let none = block_on(get_authors(&git(), &repository.repository, &[])).unwrap();
    assert_eq!(none.len(), 0);

    let duplicated = block_on(get_authors(
        &git(),
        &repository.repository,
        &[first.clone(), first],
    ));
    assert!(duplicated.is_err());
}
