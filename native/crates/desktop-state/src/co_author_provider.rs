use desktop_models::GitAuthor;

use crate::{Author, KnownAuthor, UnknownAuthor};

pub const MAXIMUM_HITS: usize = 25;
const MENTION_PREFIX: char = '@';
const NOREPLY_DOMAIN: &str = "@users.noreply.github.com";
const NOREPLY_ID_SEPARATOR: char = '+';

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct KnownUserHit {
    pub username: Option<String>,
    pub name: String,
    pub email: String,
}

impl KnownUserHit {
    fn sort_key(&self) -> String {
        self.username
            .as_deref()
            .unwrap_or(&self.name)
            .to_lowercase()
    }

    fn haystack(&self) -> String {
        let handle = self.username.as_deref().unwrap_or(&self.email);
        format!("{handle} {}", self.name).trim().to_lowercase()
    }

    pub fn author(&self) -> Author {
        Author::Known(KnownAuthor {
            name: self.name.clone(),
            email: self.email.clone(),
            username: self.username.clone(),
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum UserHit {
    Known(KnownUserHit),
    Unknown { username: String },
}

impl UserHit {
    pub fn completion_text(&self) -> String {
        match self {
            Self::Known(hit) => match &hit.username {
                Some(username) => format!("@{username}"),
                None => hit.name.clone(),
            },
            Self::Unknown { username } => format!("@{username}"),
        }
    }
}

pub trait CoAuthorProvider: Send + Sync {
    fn matching(&self, query: &str, maximum_hits: usize) -> Vec<KnownUserHit>;

    fn exact_match(&self, login: &str) -> Option<KnownUserHit>;
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HistoryAuthorProvider {
    users: Vec<KnownUserHit>,
}

pub fn login_from_email(email: &str) -> Option<String> {
    let local = email
        .len()
        .checked_sub(NOREPLY_DOMAIN.len())
        .and_then(|split| email.get(split..).zip(email.get(..split)))
        .filter(|(domain, _)| domain.eq_ignore_ascii_case(NOREPLY_DOMAIN))
        .map(|(_, local)| local)?;
    let login = local
        .split_once(NOREPLY_ID_SEPARATOR)
        .map_or(local, |(_, login)| login);
    (!login.is_empty()).then(|| login.to_owned())
}

impl HistoryAuthorProvider {
    pub fn new(authors: &[GitAuthor], own_email: Option<&str>) -> Self {
        let users = authors
            .iter()
            .filter(|author| own_email.is_none_or(|own| !author.email.eq_ignore_ascii_case(own)))
            .map(|author| KnownUserHit {
                username: login_from_email(&author.email),
                name: author.name.clone(),
                email: author.email.clone(),
            })
            .collect();
        Self { users }
    }
}

impl CoAuthorProvider for HistoryAuthorProvider {
    fn matching(&self, query: &str, maximum_hits: usize) -> Vec<KnownUserHit> {
        let needle = query.to_lowercase();
        let mut hits: Vec<(usize, &KnownUserHit)> = self
            .users
            .iter()
            .filter_map(|user| user.haystack().find(&needle).map(|index| (index, user)))
            .collect();
        hits.sort_by(|(left_index, left), (right_index, right)| {
            left_index
                .cmp(right_index)
                .then_with(|| left.sort_key().cmp(&right.sort_key()))
        });
        hits.into_iter()
            .take(maximum_hits)
            .map(|(_, user)| user.clone())
            .collect()
    }

    fn exact_match(&self, login: &str) -> Option<KnownUserHit> {
        self.users
            .iter()
            .find(|user| {
                user.username
                    .as_deref()
                    .is_some_and(|username| username.eq_ignore_ascii_case(login))
            })
            .cloned()
    }
}

fn is_query_start(character: char) -> bool {
    character.is_ascii_lowercase()
        || character.is_ascii_digit()
        || matches!(character, '\\' | '+' | '-')
}

fn is_query_continuation(character: char) -> bool {
    character.is_ascii_lowercase() || character.is_ascii_digit() || matches!(character, '_' | '-')
}

pub fn co_author_query(text: &str) -> String {
    let lowercase = text.to_lowercase();
    let rest = lowercase.strip_prefix(MENTION_PREFIX).unwrap_or(&lowercase);
    let mut characters = rest.chars();
    match characters.next() {
        Some(first) if is_query_start(first) => std::iter::once(first)
            .chain(characters.take_while(|character| is_query_continuation(*character)))
            .collect(),
        Some(_) | None => String::new(),
    }
}

fn is_added(hit: &KnownUserHit, added: &[Author]) -> bool {
    added.iter().any(|author| match (author, &hit.username) {
        (Author::Known(known), Some(username)) => known.username.as_ref() == Some(username),
        (Author::Unknown(unknown), Some(username)) => &unknown.username == username,
        (Author::Known(known), None) => known.email.eq_ignore_ascii_case(&hit.email),
        (Author::Unknown(_), None) => false,
    })
}

pub fn co_author_hits(
    provider: &dyn CoAuthorProvider,
    text: &str,
    added: &[Author],
) -> Vec<UserHit> {
    let query = co_author_query(text);
    let known = provider.matching(&query, MAXIMUM_HITS);
    let has_exact_match = known.iter().any(|hit| {
        hit.username
            .as_deref()
            .is_some_and(|username| username.eq_ignore_ascii_case(&query))
    });
    let mut hits: Vec<UserHit> = known
        .into_iter()
        .filter(|hit| !is_added(hit, added))
        .map(UserHit::Known)
        .collect();
    if !query.is_empty() && !has_exact_match {
        hits.push(UserHit::Unknown { username: query });
    }
    hits
}

pub fn resolve_hit(provider: &dyn CoAuthorProvider, hit: &UserHit, current: &[Author]) -> Author {
    let username = match hit {
        UserHit::Known(known) => return known.author(),
        UserHit::Unknown { username } => username,
    };
    let existing = current.iter().find_map(|author| match author {
        Author::Known(known)
            if known
                .username
                .as_deref()
                .is_some_and(|candidate| candidate.eq_ignore_ascii_case(username)) =>
        {
            Some(author.clone())
        }
        Author::Known(_) | Author::Unknown(_) => None,
    });
    existing
        .or_else(|| provider.exact_match(username).map(|hit| hit.author()))
        .unwrap_or_else(|| {
            Author::Unknown(UnknownAuthor {
                username: username.clone(),
            })
        })
}

#[cfg(test)]
mod tests;
