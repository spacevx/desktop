use desktop_models::GitAuthor;

use super::{
    CoAuthorProvider, HistoryAuthorProvider, KnownUserHit, UserHit, co_author_hits,
    co_author_query, login_from_email, resolve_hit,
};
use crate::{Author, KnownAuthor, UnknownAuthor};

fn git_author(name: &str, email: &str) -> GitAuthor {
    GitAuthor {
        name: name.to_owned(),
        email: email.to_owned(),
    }
}

fn provider() -> HistoryAuthorProvider {
    HistoryAuthorProvider::new(
        &[
            git_author("Mona Lisa", "mona@example.com"),
            git_author("Hubot", "1234+hubot@users.noreply.github.com"),
            git_author("Octo Cat", "octocat@users.noreply.github.com"),
            git_author("Monalisa Octocat", "monalisa@example.com"),
        ],
        Some("MONA@example.com"),
    )
}

fn hit(username: Option<&str>, name: &str, email: &str) -> KnownUserHit {
    KnownUserHit {
        username: username.map(str::to_owned),
        name: name.to_owned(),
        email: email.to_owned(),
    }
}

#[test]
fn derives_logins_from_github_noreply_addresses() {
    assert_eq!(
        login_from_email("1234+hubot@users.noreply.github.com").as_deref(),
        Some("hubot")
    );
    assert_eq!(
        login_from_email("octocat@USERS.noreply.github.com").as_deref(),
        Some("octocat")
    );
    assert_eq!(login_from_email("mona@example.com"), None);
    assert_eq!(login_from_email("@users.noreply.github.com"), None);
}

#[test]
fn extracts_the_query_like_the_co_author_expression() {
    assert_eq!(co_author_query(""), "");
    assert_eq!(co_author_query("@"), "");
    assert_eq!(co_author_query("@HuBot"), "hubot");
    assert_eq!(co_author_query("octo cat"), "octo");
    assert_eq!(co_author_query("mona.lisa"), "mona");
    assert_eq!(co_author_query(".mona"), "");
    assert_eq!(co_author_query("-a_b"), "-a_b");
}

#[test]
fn ranks_hits_by_match_position_then_handle_and_skips_the_own_identity() {
    let users = provider();
    let all: Vec<String> = users
        .matching("", 25)
        .into_iter()
        .map(|user| user.name)
        .collect();
    assert_eq!(all, ["Hubot", "Monalisa Octocat", "Octo Cat"]);
    let octo: Vec<String> = users
        .matching("octo", 25)
        .into_iter()
        .map(|user| user.name)
        .collect();
    assert_eq!(octo, ["Octo Cat", "Monalisa Octocat"]);
    assert_eq!(users.matching("", 1).len(), 1);
}

#[test]
fn offers_to_search_for_handles_that_do_not_match_exactly() {
    let users = provider();
    let hits = co_author_hits(&users, "@hu", &[]);
    assert_eq!(
        hits,
        [
            UserHit::Known(hit(
                Some("hubot"),
                "Hubot",
                "1234+hubot@users.noreply.github.com"
            )),
            UserHit::Unknown {
                username: "hu".to_owned()
            },
        ]
    );
    let exact = co_author_hits(&users, "hubot", &[]);
    assert_eq!(exact.len(), 1);
    assert!(
        co_author_hits(&users, "", &[])
            .iter()
            .all(|hit| matches!(hit, UserHit::Known(_)))
    );
}

#[test]
fn hides_authors_that_were_already_added() {
    let users = provider();
    let added = [
        Author::Known(KnownAuthor {
            name: "Hubot".to_owned(),
            email: "1234+hubot@users.noreply.github.com".to_owned(),
            username: Some("hubot".to_owned()),
        }),
        Author::Known(KnownAuthor {
            name: "Monalisa Octocat".to_owned(),
            email: "MONALISA@example.com".to_owned(),
            username: None,
        }),
    ];
    let hits = co_author_hits(&users, "", &added);
    assert_eq!(
        hits,
        [UserHit::Known(hit(
            Some("octocat"),
            "Octo Cat",
            "octocat@users.noreply.github.com"
        ))]
    );
}

#[test]
fn resolves_typed_handles_or_keeps_them_unknown() {
    let users = provider();
    let typed = |username: &str| UserHit::Unknown {
        username: username.to_owned(),
    };
    assert_eq!(
        resolve_hit(&users, &typed("HUBOT"), &[]),
        hit(
            Some("hubot"),
            "Hubot",
            "1234+hubot@users.noreply.github.com"
        )
        .author()
    );
    assert_eq!(
        resolve_hit(&users, &typed("ghost"), &[]),
        Author::Unknown(UnknownAuthor {
            username: "ghost".to_owned()
        })
    );
    assert_eq!(users.exact_match("monalisa"), None);
}
