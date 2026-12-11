use std::path::Path;

use super::{
    GitProtocol, REMOTE_EXPRESSIONS, parse_remote, parse_repository_identifier, sanitize_clone_name,
};

fn assert_parses(url: &str, hostname: &str, name: &str) {
    let remote = parse_remote(url).unwrap();
    assert_eq!(remote.hostname, hostname, "{url}");
    assert_eq!(remote.owner, "hubot", "{url}");
    assert_eq!(remote.name, name, "{url}");
}

#[test]
fn compiles_every_remote_expression() {
    assert_eq!(REMOTE_EXPRESSIONS.len(), 5);
}

#[test]
fn parses_https_urls() {
    assert_parses("https://github.com/hubot/repo.git", "github.com", "repo");
    assert_parses(
        "https://github.com/hubot/repo-git",
        "github.com",
        "repo-git",
    );
    assert_parses(
        "https://github.com/hubot/repo-git.git",
        "github.com",
        "repo-git",
    );
    assert_parses("https://github.com/hubot/repo", "github.com", "repo");
    assert_parses("https://github.com/hubot/repo/", "github.com", "repo");
    assert_parses(
        "https://monalisa@github.com/hubot/repo.git",
        "github.com",
        "repo",
    );
    let remote = parse_remote("https://github.com/hubot/repo.git").unwrap();
    assert_eq!(remote.protocol, GitProtocol::Https);
}

#[test]
fn parses_ssh_urls() {
    assert_parses("git@github.com:hubot/repo.git", "github.com", "repo");
    assert_parses("niik@niik.ghe.com:hubot/repo.git", "niik.ghe.com", "repo");
    assert_parses("git@github.com:hubot/repo", "github.com", "repo");
    assert_parses("git@github.com:hubot/repo-git", "github.com", "repo-git");
    assert_parses(
        "git@github.com:hubot/repo-git.git",
        "github.com",
        "repo-git",
    );
    assert_parses("git@github.com:hubot/repo/", "github.com", "repo");
    let remote = parse_remote("git@github.com:hubot/repo.git").unwrap();
    assert_eq!(remote.protocol, GitProtocol::Ssh);
}

#[test]
fn parses_git_urls() {
    assert_parses("git:github.com/hubot/repo.git", "github.com", "repo");
    assert_parses("git:github.com/hubot/repo", "github.com", "repo");
    assert_parses("git:github.com/hubot/repo/", "github.com", "repo");
}

#[test]
fn parses_ssh_urls_with_the_ssh_prefix() {
    assert_parses("ssh://git@github.com/hubot/repo", "github.com", "repo");
    assert_parses("ssh://git@github.com/hubot/repo/", "github.com", "repo");
}

#[test]
fn does_not_parse_urls_missing_the_repository_name() {
    assert_eq!(parse_remote("https://github.com/someuser//"), None);
    assert_eq!(parse_remote("git@github.com:hubot/"), None);
    assert_eq!(parse_remote("git:github.com/hubot/"), None);
}

#[test]
fn does_not_parse_urls_missing_the_repository_owner() {
    assert_eq!(parse_remote("https://github.com//somerepo"), None);
    assert_eq!(parse_remote("git@github.com:/somerepo"), None);
    assert_eq!(parse_remote("git:github.com/hubot/"), None);
}

#[test]
fn sanitize_clone_name_returns_a_simple_name_unchanged() {
    assert_eq!(sanitize_clone_name("Hello-World"), Some("Hello-World"));
}

#[test]
fn sanitize_clone_name_extracts_the_last_component_from_a_backslash_separated_traversal() {
    assert_eq!(sanitize_clone_name(r"x..\..\..\..\foo"), Some("foo"));
}

#[test]
fn sanitize_clone_name_rejects_names_that_resolve_to_a_traversal_or_nothing() {
    assert_eq!(sanitize_clone_name(".."), None);
    assert_eq!(sanitize_clone_name(""), None);
    assert_eq!(sanitize_clone_name(".git"), None);
}

#[test]
fn sanitize_clone_name_does_not_traverse_from_the_default_base_path() {
    assert_eq!(sanitize_clone_name(r"x..\..\..\../.ssh"), Some(".ssh"));
}

#[test]
fn normal_urls_are_unchanged_after_sanitization() {
    for url in [
        "https://github.com/octocat/Hello-World.git",
        "git@github.com:octocat/Hello-World.git",
        "octocat/Hello-World",
    ] {
        let identifier = parse_repository_identifier(url).unwrap();
        assert_eq!(sanitize_clone_name(&identifier.name), Some("Hello-World"));
        assert_eq!(identifier.owner, "octocat");
    }
}

#[test]
fn a_traversal_payload_clone_path_stays_contained() {
    let identifier =
        parse_repository_identifier(r"https://evil.com/owner/x..\..\..\.\.ssh.git").unwrap();
    let safe_name = sanitize_clone_name(&identifier.name).unwrap();
    let base_directory = Path::new(r"C:\Users\victim\Documents\GitHub");
    let resolved = std::path::absolute(base_directory.join(safe_name)).unwrap();
    assert!(resolved.starts_with(base_directory));
    assert_eq!(resolved, base_directory.join(".ssh"));
}

#[test]
fn reads_owner_and_name_shortcuts_only_with_two_components() {
    let identifier = parse_repository_identifier("octocat/Hello-World").unwrap();
    assert_eq!(identifier.hostname, None);
    assert_eq!(
        parse_repository_identifier("https://github.com/octocat/Hello-World")
            .unwrap()
            .hostname
            .as_deref(),
        Some("github.com")
    );
    for url in ["octocat", "octocat/", "/Hello-World", "a/b/c"] {
        assert_eq!(parse_repository_identifier(url), None, "{url}");
    }
}
