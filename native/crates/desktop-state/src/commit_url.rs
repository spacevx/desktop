use std::fmt::Write as _;

use desktop_models::{GitHubRepository, Repository};
use sha2::{Digest, Sha256};

const DOT_COM_API_ENDPOINT: &str = "https://api.github.com";
const VIEW_ON_GITHUB: &str = "View on GitHub";
const VIEW_ON_GITHUB_ENTERPRISE: &str = "View on GitHub Enterprise";

pub fn view_on_github_label(repository: &Repository) -> &'static str {
    match &repository.github_repository {
        Some(github_repository) if github_repository.endpoint() != DOT_COM_API_ENDPOINT => {
            VIEW_ON_GITHUB_ENTERPRISE
        }
        Some(_) | None => VIEW_ON_GITHUB,
    }
}

fn file_hash(path: &str) -> String {
    Sha256::digest(path.as_bytes())
        .iter()
        .fold(String::new(), |mut hash, byte| {
            let _ = write!(hash, "{byte:02x}");
            hash
        })
}

pub fn commit_url(
    github_repository: &GitHubRepository,
    sha: &str,
    file_path: Option<&str>,
) -> Option<String> {
    let base = github_repository.html_url.as_deref()?;
    Some(match file_path {
        Some(path) => format!("{base}/commit/{sha}#diff-{}", file_hash(path)),
        None => format!("{base}/commit/{sha}"),
    })
}

#[cfg(test)]
mod tests {
    use desktop_models::{GitHubRepository, Owner, Repository, RepositoryPath};

    use super::{commit_url, view_on_github_label};

    fn github(endpoint: &str, html_url: Option<&str>) -> GitHubRepository {
        GitHubRepository {
            name: "desktop".to_owned(),
            owner: Owner {
                login: "desktop".to_owned(),
                endpoint: endpoint.to_owned(),
                id: 1,
                kind: None,
            },
            database_id: 1,
            is_private: None,
            html_url: html_url.map(str::to_owned),
            clone_url: None,
            has_issues_enabled: None,
            is_archived: None,
            permission: None,
            parent: None,
        }
    }

    #[test]
    fn links_a_commit_and_one_of_its_files() {
        let repository = github(
            "https://api.github.com",
            Some("https://github.com/desktop/desktop"),
        );
        assert_eq!(
            commit_url(&repository, "abc", None).as_deref(),
            Some("https://github.com/desktop/desktop/commit/abc")
        );
        assert_eq!(
            commit_url(&repository, "abc", Some("README.md")).as_deref(),
            Some(
                "https://github.com/desktop/desktop/commit/abc#diff-b335630551682c19a781afebcf4d07bf978fb1f8ac04c6bf87428ed5106870f5"
            )
        );
        assert!(commit_url(&github("https://api.github.com", None), "abc", None).is_none());
    }

    #[test]
    fn names_the_enterprise_site() {
        let path = RepositoryPath::new(std::env::temp_dir()).unwrap();
        let mut repository = Repository::new(path, 1);
        assert_eq!(view_on_github_label(&repository), "View on GitHub");
        repository.github_repository = Some(github("https://ghe.example.com/api/v3", None));
        assert_eq!(
            view_on_github_label(&repository),
            "View on GitHub Enterprise"
        );
    }
}
