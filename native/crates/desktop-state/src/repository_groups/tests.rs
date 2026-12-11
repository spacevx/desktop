use desktop_models::{GitHubRepository, Owner, Repository, RepositoryPath};

use super::{
    RepositoryGroupKind, group_repositories, repository_display_title, repository_id_of_key,
};

const DOT_COM: &str = "https://api.github.com";
const ENTERPRISE: &str = "https://ghe.example.com/api/v3";

fn local(id: i64, name: &str) -> Repository {
    Repository::new(
        RepositoryPath::new(format!(r"C:\code\{id}\{name}")).unwrap(),
        id,
    )
}

fn hosted(id: i64, owner: &str, name: &str, endpoint: &str) -> Repository {
    let mut repository = local(id, name);
    repository.github_repository = Some(GitHubRepository {
        name: name.to_owned(),
        owner: Owner {
            login: owner.to_owned(),
            endpoint: endpoint.to_owned(),
            id: 1,
            kind: None,
        },
        database_id: id,
        is_private: None,
        html_url: None,
        clone_url: None,
        has_issues_enabled: None,
        is_archived: None,
        permission: None,
        parent: None,
    });
    repository
}

fn labels(repositories: &[Repository], recent: &[i64]) -> Vec<(String, Vec<String>)> {
    group_repositories(repositories, recent)
        .into_iter()
        .map(|group| {
            let titles = group.items.into_iter().map(|item| item.title).collect();
            (group.kind.label().to_owned(), titles)
        })
        .collect()
}

#[test]
fn groups_by_owner_then_host_then_other() {
    let repositories = [
        local(1, "notes"),
        hosted(2, "desktop", "desktop", DOT_COM),
        hosted(3, "acme", "tools", ENTERPRISE),
        hosted(4, "cli", "cli", DOT_COM),
        hosted(5, "desktop", "dugite", DOT_COM),
    ];
    assert_eq!(
        labels(&repositories, &[]),
        vec![
            ("cli".to_owned(), vec!["cli".to_owned()]),
            (
                "desktop".to_owned(),
                vec!["desktop".to_owned(), "dugite".to_owned()]
            ),
            ("ghe.example.com".to_owned(), vec!["tools".to_owned()]),
            ("Other".to_owned(), vec!["notes".to_owned()]),
        ]
    );
}

#[test]
fn sorts_by_title_without_regard_to_case_and_prefers_the_alias() {
    let mut aliased = local(3, "zeta");
    aliased.alias = Some("Beta".to_owned());
    let repositories = [local(1, "charlie"), local(2, "Alpha"), aliased];
    assert_eq!(
        labels(&repositories, &[]),
        vec![(
            "Other".to_owned(),
            vec!["Alpha".to_owned(), "Beta".to_owned(), "charlie".to_owned()]
        )]
    );
    assert_eq!(repository_display_title(&repositories[2]), "Beta");
}

#[test]
fn shows_recent_repositories_only_past_the_threshold() {
    let mut repositories: Vec<Repository> = (1..=7)
        .map(|id| local(id, &format!("repository-{id}")))
        .collect();
    assert_eq!(labels(&repositories, &[2, 5]).len(), 1);
    repositories.push(local(8, "repository-8"));
    let groups = group_repositories(&repositories, &[2, 5]);
    assert_eq!(groups[0].kind, RepositoryGroupKind::Recent);
    let keys: Vec<&str> = groups[0]
        .items
        .iter()
        .map(|item| item.key.as_str())
        .collect();
    assert_eq!(keys, vec!["recent:2", "recent:5"]);
    assert_eq!(groups[1].items.len(), 8);
    assert_eq!(groups[1].items[0].key, "1");
}

#[test]
fn disambiguates_duplicates_in_enterprise_and_recent_groups() {
    let mut repositories = vec![
        hosted(1, "acme", "tools", ENTERPRISE),
        hosted(2, "labs", "tools", ENTERPRISE),
        hosted(3, "desktop", "tools", DOT_COM),
        hosted(4, "desktop", "desktop", DOT_COM),
    ];
    repositories.extend((5..=9).map(|id| local(id, &format!("repository-{id}"))));
    let groups = group_repositories(&repositories, &[3, 4]);
    let recent = &groups[0];
    assert_eq!(recent.items[0].title, "desktop");
    assert!(!recent.items[0].needs_disambiguation);
    assert!(recent.items[1].needs_disambiguation);
    assert_eq!(recent.items[1].owner_prefix().as_deref(), Some("desktop/"));
    let dot_com = &groups[1];
    assert!(dot_com.items.iter().all(|item| !item.needs_disambiguation));
    assert_eq!(dot_com.items[0].owner_prefix(), None);
    let enterprise = &groups[2];
    assert!(
        enterprise
            .items
            .iter()
            .all(|item| item.needs_disambiguation)
    );
    assert_eq!(enterprise.items[0].owner_prefix().as_deref(), Some("acme/"));
}

#[test]
fn reads_the_repository_id_back_from_a_key() {
    assert_eq!(repository_id_of_key("12"), Some(12));
    assert_eq!(repository_id_of_key("recent:12"), Some(12));
    assert_eq!(repository_id_of_key("header"), None);
}
