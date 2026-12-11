use std::{
    error::Error,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use desktop_models::{
    AccountKind, BranchName, CommitSha, GitHubRepository, Repository, RepositoryPath,
    RepositoryPermission,
};
use desktop_storage::{
    Database, StorageError, github_repositories,
    github_repositories::GitHubRepositoryData,
    issues::{self, Issue, IssueChanges},
    mentionable_cache::{self, MentionableCacheEntry},
    mentionables::{self, MentionableUser},
    owners, preferences, protected_branches,
    pull_requests::{self, PullRequestChanges, PullRequestRecord, PullRequestRefRecord},
    pull_requests_last_updated,
    repositories::{self, NewRepository, RepositoryAssociation},
};

type TestResult = Result<(), Box<dyn Error>>;

const ENDPOINT: &str = "https://api.github.com";

fn time(milliseconds: u64) -> SystemTime {
    UNIX_EPOCH + Duration::from_millis(milliseconds)
}

fn add_repository(database: &Database, path: &str) -> Result<Repository, Box<dyn Error>> {
    let repository = NewRepository::new(RepositoryPath::new(path)?);
    Ok(repositories::insert(database, &repository)?)
}

fn upsert_github_repository(
    database: &Database,
    login: &str,
    permission: Option<RepositoryPermission>,
) -> Result<GitHubRepository, StorageError> {
    database.transaction(|database| {
        let owner = owners::put(database, ENDPOINT, "my-user", Some(AccountKind::User))?;
        let existing = github_repositories::find(database, owner.id, "my-repo", login)?;
        let data = GitHubRepositoryData {
            is_private: Some(true),
            html_url: Some("https://github.com/my-user/my-repo".to_owned()),
            clone_url: Some("https://github.com/my-user/my-repo".to_owned()),
            has_issues_enabled: Some(true),
            is_archived: Some(false),
            permission,
            last_prune_date: existing.and_then(|record| record.data.last_prune_date),
            ..GitHubRepositoryData::skeleton(owner.id, "my-repo", login)
        };
        let id = github_repositories::upsert(database, &data)?;
        github_repositories::load(database, id)?.ok_or(StorageError::MissingRecord {
            table: "github_repositories",
            id,
        })
    })
}

fn assign(
    database: &Database,
    repository: &Repository,
    github_repository: &GitHubRepository,
    login: Option<&str>,
) -> Result<Repository, StorageError> {
    database.transaction(|database| {
        let scoped =
            github_repositories::for_account(database, github_repository.database_id, login)?;
        let association = RepositoryAssociation {
            github_repository_id: Some(scoped.database_id),
            login: login.map(str::to_owned),
            account_endpoint: None,
        };
        repositories::update_association(database, repository.id, &association)?;
        repositories::get(database, repository.id)?.ok_or(StorageError::MissingRecord {
            table: "repositories",
            id: repository.id,
        })
    })
}

fn pull_request(base: i64, head: i64, number: u32) -> Result<PullRequestRecord, Box<dyn Error>> {
    let reference = |repository_id, name| -> Result<PullRequestRefRecord, Box<dyn Error>> {
        Ok(PullRequestRefRecord {
            repository_id,
            name: BranchName::new(name)?,
            sha: CommitSha::new("0123456789abcdef0123456789abcdef01234567")?,
        })
    };
    Ok(PullRequestRecord {
        number,
        title: "A pull request".to_owned(),
        body: String::new(),
        created_at: time(1_000),
        updated_at: time(2_000),
        head: reference(head, "feature")?,
        base: reference(base, "main")?,
        author: "alice".to_owned(),
        is_draft: false,
    })
}

#[test]
fn adds_a_new_github_repository() -> TestResult {
    let database = Database::open_in_memory()?;
    let repository = add_repository(&database, r"C:\some\cool\path")?;
    let github_repository =
        upsert_github_repository(&database, "", Some(RepositoryPermission::Write))?;
    assign(&database, &repository, &github_repository, None)?;

    let repositories = repositories::all(&database)?;
    let stored = repositories
        .first()
        .unwrap()
        .github_repository
        .as_ref()
        .unwrap();
    assert_eq!(stored.is_private, Some(true));
    assert!(!stored.is_fork());
    assert_eq!(
        stored.html_url.as_deref(),
        Some("https://github.com/my-user/my-repo")
    );
    Ok(())
}

#[test]
fn reuses_an_existing_github_repository() -> TestResult {
    let database = Database::open_in_memory()?;
    let first = add_repository(&database, r"C:\some\cool\path")?;
    let second = add_repository(&database, r"C:\some\other\path")?;
    let github_repository = upsert_github_repository(&database, "", None)?;
    let first = assign(&database, &first, &github_repository, None)?;
    let again = upsert_github_repository(&database, "", None)?;
    let second = assign(&database, &second, &again, None)?;
    assert_eq!(
        first.github_repository.unwrap().database_id,
        second.github_repository.unwrap().database_id
    );
    Ok(())
}

#[test]
fn isolates_permissions_for_two_local_copies_assigned_to_different_accounts() -> TestResult {
    let database = Database::open_in_memory()?;
    let first = add_repository(&database, r"C:\first")?;
    let second = add_repository(&database, r"C:\second")?;
    let alice = upsert_github_repository(&database, "alice", Some(RepositoryPermission::Write))?;
    let bob = upsert_github_repository(&database, "bob", Some(RepositoryPermission::Read))?;
    assign(&database, &first, &alice, Some("alice"))?;
    assign(&database, &second, &bob, Some("bob"))?;
    assert_ne!(alice.database_id, bob.database_id);

    upsert_github_repository(&database, "ALICE", Some(RepositoryPermission::Admin))?;
    let reloaded = repositories::all(&database)?;
    let stored: Vec<_> = reloaded
        .iter()
        .filter_map(|repository| repository.github_repository.as_ref())
        .map(|repository| (repository.database_id, repository.permission))
        .collect();
    assert_eq!(
        stored,
        [
            (alice.database_id, Some(RepositoryPermission::Admin)),
            (bob.database_id, Some(RepositoryPermission::Read)),
        ]
    );
    Ok(())
}

#[test]
fn changes_cache_identity_and_clears_unknown_permissions_when_switching_accounts() -> TestResult {
    let database = Database::open_in_memory()?;
    let repository = add_repository(&database, r"C:\first")?;
    let alice = upsert_github_repository(&database, "alice", Some(RepositoryPermission::Write))?;
    let assigned = assign(&database, &repository, &alice, Some("alice"))?;
    let assigned_github_repository = assigned.github_repository.as_ref().unwrap();

    let switched = assign(
        &database,
        &assigned,
        assigned_github_repository,
        Some("bob"),
    )?;
    let switched_github_repository = switched.github_repository.as_ref().unwrap();
    assert_ne!(switched_github_repository.database_id, alice.database_id);
    assert_eq!(switched_github_repository.permission, None);
    assert_eq!(switched.login.as_deref(), Some("bob"));

    let restored = assign(
        &database,
        &switched,
        switched_github_repository,
        Some("ALICE"),
    )?;
    let restored_github_repository = restored.github_repository.unwrap();
    assert_eq!(restored_github_repository.database_id, alice.database_id);
    assert_eq!(
        restored_github_repository.permission,
        Some(RepositoryPermission::Write)
    );
    Ok(())
}

#[test]
fn keeps_pull_requests_and_branch_protections_account_specific() -> TestResult {
    let database = Database::open_in_memory()?;
    let alice = upsert_github_repository(&database, "alice", None)?.database_id;
    let bob = upsert_github_repository(&database, "bob", None)?.database_id;

    let upserted = [pull_request(alice, alice, 1)?];
    let changes = PullRequestChanges {
        repository_id: alice,
        deleted: &[],
        upserted: &upserted,
        last_updated: time(2_000),
    };
    pull_requests::store(&database, &changes)?;
    protected_branches::replace(&database, alice, &[BranchName::new("main")?])?;

    assert_eq!(pull_requests::for_repository(&database, alice)?, upserted);
    assert_eq!(pull_requests::for_repository(&database, bob)?.len(), 0);
    assert_eq!(
        pull_requests_last_updated::get(&database, alice)?,
        Some(time(2_000))
    );
    assert_eq!(pull_requests_last_updated::get(&database, bob)?, None);
    assert!(protected_branches::has_any(&database, alice)?);
    assert!(!protected_branches::has_any(&database, bob)?);
    Ok(())
}

#[test]
fn caches_issues_and_mentionable_users_per_github_repository() -> TestResult {
    let database = Database::open_in_memory()?;
    let repository_id = upsert_github_repository(&database, "", None)?.database_id;
    let open = [Issue {
        number: 7,
        title: "Crash on launch".to_owned(),
        updated_at: Some(time(3_000)),
    }];
    let changes = IssueChanges {
        closed_numbers: &[],
        open: &open,
    };
    issues::store(&database, repository_id, &changes)?;
    assert_eq!(issues::for_repository(&database, repository_id)?, open);
    assert_eq!(
        issues::latest_updated_at(&database, repository_id)?,
        Some(time(3_000))
    );

    let entry = MentionableCacheEntry {
        github_repository_id: repository_id,
        last_updated: time(4_000),
        etag: Some("etag".to_owned()),
    };
    let users = [MentionableUser {
        login: "alice".to_owned(),
        name: None,
        email: "alice@users.noreply.github.com".to_owned(),
        avatar_url: "https://avatars.githubusercontent.com/alice".to_owned(),
    }];
    mentionables::replace_for_repository(&database, &entry, &users)?;
    assert_eq!(
        mentionables::for_repository(&database, repository_id)?,
        users
    );
    assert_eq!(
        mentionable_cache::get(&database, repository_id)?,
        Some(entry)
    );
    Ok(())
}

#[test]
fn persists_every_table_across_two_openings_of_the_same_file() -> TestResult {
    let directory = tempfile::tempdir()?;
    let path = directory
        .path()
        .join("GitHub Desktop Native")
        .join("desktop.sqlite3");

    let database = Database::open(&path)?;
    let repository = add_repository(&database, r"C:\some\cool\path")?;
    let github_repository =
        upsert_github_repository(&database, "alice", Some(RepositoryPermission::Admin))?;
    let assigned = assign(&database, &repository, &github_repository, Some("alice"))?;
    preferences::set_boolean(&database, "has-shown-welcome-flow", true)?;
    let version = database.schema_version()?;
    drop(database);

    let reopened = Database::open(&path)?;
    assert_eq!(reopened.schema_version()?, version);
    assert_eq!(repositories::all(&reopened)?, [assigned]);
    assert_eq!(
        preferences::get_boolean(&reopened, "has-shown-welcome-flow")?,
        Some(true)
    );
    Ok(())
}
