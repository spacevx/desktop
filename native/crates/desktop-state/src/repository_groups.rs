use std::collections::{BTreeMap, HashMap, HashSet};

use desktop_git::html_url_for_endpoint;
use desktop_models::Repository;

const RECENT_REPOSITORIES_THRESHOLD: usize = 7;
const SCHEME_SEPARATOR: &str = "://";
const DOT_COM_HOST: &str = "github.com";
const RECENT_KEY_PREFIX: &str = "recent:";

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum RepositoryGroupKind {
    Recent,
    DotCom { owner: String },
    Enterprise { host: String },
    Other,
}

impl RepositoryGroupKind {
    fn sort_key(&self) -> String {
        match self {
            Self::Recent => "0:recent".to_owned(),
            Self::DotCom { owner } => format!("1:dotcom:{owner}"),
            Self::Enterprise { host } => format!("2:enterprise:{host}"),
            Self::Other => "3:other".to_owned(),
        }
    }

    pub fn label(&self) -> &str {
        match self {
            Self::Recent => "Recent",
            Self::DotCom { owner } => owner,
            Self::Enterprise { host } => host,
            Self::Other => "Other",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RepositoryListItem {
    pub key: String,
    pub repository: Repository,
    pub title: String,
    pub needs_disambiguation: bool,
}

impl RepositoryListItem {
    pub fn owner_prefix(&self) -> Option<String> {
        let github_repository = self.repository.github_repository.as_ref()?;
        self.needs_disambiguation
            .then(|| format!("{}/", github_repository.owner.login))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RepositoryGroup {
    pub kind: RepositoryGroupKind,
    pub items: Vec<RepositoryListItem>,
}

pub fn repository_display_title(repository: &Repository) -> String {
    repository
        .alias
        .clone()
        .unwrap_or_else(|| repository.name())
}

pub fn repository_id_of_key(key: &str) -> Option<i64> {
    key.strip_prefix(RECENT_KEY_PREFIX)
        .unwrap_or(key)
        .parse()
        .ok()
}

fn host_of_endpoint(endpoint: &str) -> String {
    let url = html_url_for_endpoint(endpoint);
    let without_scheme = url
        .split_once(SCHEME_SEPARATOR)
        .map_or(url.as_str(), |(_, rest)| rest);
    without_scheme
        .split('/')
        .next()
        .unwrap_or(without_scheme)
        .to_owned()
}

fn group_of(repository: &Repository) -> RepositoryGroupKind {
    let Some(github_repository) = &repository.github_repository else {
        return RepositoryGroupKind::Other;
    };
    let host = host_of_endpoint(github_repository.endpoint());
    if host == DOT_COM_HOST {
        RepositoryGroupKind::DotCom {
            owner: github_repository.owner.login.clone(),
        }
    } else {
        RepositoryGroupKind::Enterprise { host }
    }
}

fn title_counts<'a>(
    groups: impl Iterator<Item = (&'a RepositoryGroupKind, &'a [&'a Repository])>,
) -> HashMap<String, usize> {
    let mut counts = HashMap::new();
    for (kind, repositories) in groups {
        if *kind == RepositoryGroupKind::Recent {
            continue;
        }
        for repository in repositories.iter().copied() {
            *counts
                .entry(repository_display_title(repository))
                .or_default() += 1;
        }
    }
    counts
}

fn sorted_items(
    kind: &RepositoryGroupKind,
    repositories: &[&Repository],
    all_titles: &HashMap<String, usize>,
) -> Vec<RepositoryListItem> {
    let group_titles = title_counts(std::iter::once((kind, repositories)));
    let is_duplicated = |counts: &HashMap<String, usize>, title: &str| {
        counts.get(title).copied().unwrap_or_default() > 1
    };
    let mut items: Vec<RepositoryListItem> = repositories
        .iter()
        .map(|repository| {
            let title = repository_display_title(repository);
            let (key, needs_disambiguation) = match kind {
                RepositoryGroupKind::Recent => (
                    format!("{RECENT_KEY_PREFIX}{}", repository.id),
                    is_duplicated(all_titles, &title),
                ),
                RepositoryGroupKind::Enterprise { .. } => (
                    repository.id.to_string(),
                    is_duplicated(&group_titles, &title),
                ),
                RepositoryGroupKind::DotCom { .. } | RepositoryGroupKind::Other => {
                    (repository.id.to_string(), false)
                }
            };
            RepositoryListItem {
                key,
                repository: (*repository).clone(),
                title,
                needs_disambiguation,
            }
        })
        .collect();
    items.sort_by_cached_key(|item| item.title.to_lowercase());
    items
}

pub fn group_repositories(
    repositories: &[Repository],
    recent_repositories: &[i64],
) -> Vec<RepositoryGroup> {
    let has_recent_group = repositories.len() > RECENT_REPOSITORIES_THRESHOLD;
    let recent: HashSet<i64> = if has_recent_group {
        recent_repositories.iter().copied().collect()
    } else {
        HashSet::new()
    };
    let mut groups: BTreeMap<String, (RepositoryGroupKind, Vec<&Repository>)> = BTreeMap::new();
    let mut add = |kind: RepositoryGroupKind, repository| {
        let entry = groups
            .entry(kind.sort_key())
            .or_insert_with(|| (kind, Vec::new()));
        entry.1.push(repository);
    };
    for repository in repositories {
        if recent.contains(&repository.id) {
            add(RepositoryGroupKind::Recent, repository);
        }
        add(group_of(repository), repository);
    }
    let all_titles = title_counts(
        groups
            .values()
            .map(|(kind, members)| (kind, members.as_slice())),
    );
    groups
        .values()
        .map(|(kind, members)| RepositoryGroup {
            kind: kind.clone(),
            items: sorted_items(kind, members, &all_titles),
        })
        .collect()
}

#[cfg(test)]
mod tests;
