use desktop_models::{
    Commit, CommitData, CommitIdentity, CommitSha, Remote, RemoteName, Repository, RepositoryPath,
    Trailer,
};

use super::{
    Author, KnownAuthor, Removability, UnknownAuthor, co_author_trailers, is_github_hosted,
    restore_co_authors, unknown_usernames,
};

fn known(name: &str, email: &str, username: Option<&str>) -> Author {
    Author::Known(KnownAuthor {
        name: name.to_owned(),
        email: email.to_owned(),
        username: username.map(str::to_owned),
    })
}

fn unknown(username: &str) -> Author {
    Author::Unknown(UnknownAuthor {
        username: username.to_owned(),
    })
}

fn trailer(token: &str, value: &str) -> Trailer {
    Trailer {
        token: token.to_owned(),
        value: value.to_owned(),
    }
}

fn commit(body: &str, trailers: Vec<Trailer>) -> Commit {
    let identity = CommitIdentity::parse("Mona <mona@github.com> 1475670580 +0000").unwrap();
    Commit::from(CommitData {
        sha: CommitSha::new("7cd6640e5b6ca8dbfd0b33d0281ebe702127079c").unwrap(),
        short_sha: "7cd6640".to_owned(),
        summary: "Summary".to_owned(),
        body: body.to_owned(),
        author: identity.clone(),
        committer: identity,
        parent_shas: Vec::new(),
        trailers,
        tags: Vec::new(),
    })
}

#[test]
fn displays_known_and_unknown_authors_as_desktop_does() {
    let hubot = known("Hubot", "hubot@github.com", Some("hubot"));
    let anonymous = known("Mona Lisa", "mona@example.com", None);
    assert_eq!(hubot.display_text(), "@hubot");
    assert_eq!(hubot.full_text(), "@hubot (Hubot)");
    assert_eq!(anonymous.display_text(), "Mona Lisa");
    assert_eq!(anonymous.full_text(), "Mona Lisa");
    assert_eq!(unknown("ghost").display_text(), "@ghost");
    assert_eq!(
        unknown("ghost").tooltip().as_deref(),
        Some("Could not find user with username ghost")
    );
    assert_eq!(hubot.tooltip(), None);
}

#[test]
fn describes_authors_for_assistive_technology() {
    assert_eq!(
        known("Hubot", "hubot@github.com", Some("hubot")).accessible_label(Removability::Removable),
        "@hubot (Hubot) press backspace or delete to remove"
    );
    assert_eq!(
        unknown("ghost").accessible_label(Removability::Removable),
        "ghost, user not found, press backspace or delete to remove"
    );
    assert_eq!(
        unknown("ghost").accessible_label(Removability::Fixed),
        "ghost, user not found"
    );
    assert_eq!(
        known("Hubot", "hubot@github.com", Some("hubot")).announcement("Added"),
        "Added hubot (Hubot)"
    );
    assert_eq!(unknown("ghost").announcement("Removed"), "Removed ghost");
}

#[test]
fn writes_known_authors_as_trailers_and_skips_unknown_ones() {
    let authors = [
        known("Hubot", "hubot@github.com", Some("hubot")),
        unknown("ghost"),
        known("Mona Lisa", "mona@example.com", None),
    ];
    assert_eq!(
        co_author_trailers(&authors),
        [
            trailer("Co-Authored-By", "Hubot <hubot@github.com>"),
            trailer("Co-Authored-By", "Mona Lisa <mona@example.com>"),
        ]
    );
    assert_eq!(unknown_usernames(&authors), ["ghost"]);
}

fn repository(remote_urls: &[&str]) -> (Repository, Vec<Remote>) {
    let repository = Repository::unsaved(RepositoryPath::new("C:/work").unwrap());
    let remotes = remote_urls
        .iter()
        .map(|url| Remote {
            name: RemoteName::new("origin").unwrap(),
            url: (*url).to_owned(),
        })
        .collect();
    (repository, remotes)
}

#[test]
fn enables_co_authors_only_for_repositories_on_github_dot_com() {
    let (local, none) = repository(&[]);
    assert!(!is_github_hosted(&local, &none));
    let (repository_a, https) = repository(&["https://github.com/desktop/desktop.git"]);
    assert!(is_github_hosted(&repository_a, &https));
    let (repository_b, ssh) = repository(&["git@github.com:desktop/desktop.git"]);
    assert!(is_github_hosted(&repository_b, &ssh));
    let (repository_c, other) = repository(&["https://gitlab.com/desktop/desktop.git"]);
    assert!(!is_github_hosted(&repository_c, &other));
}

#[test]
fn restores_the_body_without_the_co_author_trailers() {
    let body = "Details\n\nCo-authored-by: Hubot <hubot@github.com>\nSigned-off-by: Mona <mona@github.com>\nCo-Authored-By: Octo Cat <octo@github.com>";
    let trailers = vec![
        trailer("Co-authored-by", "Hubot <hubot@github.com>"),
        trailer("Signed-off-by", "Mona <mona@github.com>"),
        trailer("Co-Authored-By", "Octo Cat <octo@github.com>"),
    ];
    let current = [known("Hubot", "hubot@github.com", Some("hubot"))];
    let restored = restore_co_authors(&commit(body, trailers), &current).unwrap();
    assert_eq!(
        restored.description,
        "Details\n\nSigned-off-by: Mona <mona@github.com>"
    );
    assert_eq!(
        restored.authors,
        [
            known("Hubot", "hubot@github.com", Some("hubot")),
            known("Octo Cat", "octo@github.com", None),
        ]
    );
}

#[test]
fn leaves_commits_without_co_authors_alone() {
    let trailers = vec![trailer("Signed-off-by", "Mona <mona@github.com>")];
    assert_eq!(
        restore_co_authors(
            &commit("Signed-off-by: Mona <mona@github.com>", trailers),
            &[]
        ),
        None
    );
}

#[test]
fn ignores_lines_that_only_look_like_trailers() {
    let body = "Co-authored-by: Someone <someone@example.com> said hi\n\nCo-authored-by: Hubot <hubot@github.com>";
    let trailers = vec![trailer("Co-authored-by", "Hubot <hubot@github.com>")];
    let restored = restore_co_authors(&commit(body, trailers), &[]).unwrap();
    assert_eq!(
        restored.description,
        "Co-authored-by: Someone <someone@example.com> said hi"
    );
    assert_eq!(restored.authors, [known("Hubot", "hubot@github.com", None)]);
}
