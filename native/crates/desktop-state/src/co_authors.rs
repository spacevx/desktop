use desktop_git::parse_remote;
use desktop_models::{Commit, GitAuthor, Remote, Repository, Trailer};

use crate::SquashPlan;

const CO_AUTHORED_BY_TOKEN: &str = "Co-Authored-By";
const CO_AUTHORED_BY_PREFIX: &str = "co-authored-by";
const DOT_COM_HOST: &str = "github.com";
const LINE_SEPARATOR: char = '\n';

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct KnownAuthor {
    pub name: String,
    pub email: String,
    pub username: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct UnknownAuthor {
    pub username: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Removability {
    Removable,
    Fixed,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Author {
    Known(KnownAuthor),
    Unknown(UnknownAuthor),
}

impl Author {
    pub fn username(&self) -> Option<&str> {
        match self {
            Self::Known(author) => author.username.as_deref(),
            Self::Unknown(author) => Some(&author.username),
        }
    }

    pub fn display_text(&self) -> String {
        match self {
            Self::Known(KnownAuthor {
                name,
                username: None,
                ..
            }) => name.clone(),
            Self::Known(KnownAuthor {
                username: Some(username),
                ..
            })
            | Self::Unknown(UnknownAuthor { username }) => format!("@{username}"),
        }
    }

    pub fn full_text(&self) -> String {
        match self {
            Self::Known(KnownAuthor {
                name,
                username: Some(username),
                ..
            }) => format!("@{username} ({name})"),
            Self::Known(_) | Self::Unknown(_) => self.display_text(),
        }
    }

    pub fn accessible_label(&self, removability: Removability) -> String {
        let instruction = "press backspace or delete to remove";
        match (self, removability) {
            (Self::Known(_), Removability::Removable) => {
                format!("{} {instruction}", self.full_text())
            }
            (Self::Known(_), Removability::Fixed) => self.full_text(),
            (Self::Unknown(author), Removability::Removable) => {
                format!("{}, user not found, {instruction}", author.username)
            }
            (Self::Unknown(author), Removability::Fixed) => {
                format!("{}, user not found", author.username)
            }
        }
    }

    pub fn tooltip(&self) -> Option<String> {
        match self {
            Self::Known(_) => None,
            Self::Unknown(author) => Some(format!(
                "Could not find user with username {}",
                author.username
            )),
        }
    }

    pub fn announcement(&self, verb: &str) -> String {
        match self {
            Self::Known(KnownAuthor {
                name,
                username: Some(username),
                ..
            }) => format!("{verb} {username} ({name})"),
            Self::Known(KnownAuthor { name, .. }) => format!("{verb} {name}"),
            Self::Unknown(author) => format!("{verb} {}", author.username),
        }
    }

    pub const fn is_known(&self) -> bool {
        matches!(self, Self::Known(_))
    }
}

pub fn co_author_trailers(authors: &[Author]) -> Vec<Trailer> {
    authors
        .iter()
        .filter_map(|author| match author {
            Author::Known(author) => Some(Trailer {
                token: CO_AUTHORED_BY_TOKEN.to_owned(),
                value: format!("{} <{}>", author.name, author.email),
            }),
            Author::Unknown(_) => None,
        })
        .collect()
}

pub fn authors_from_git(authors: &[GitAuthor]) -> Vec<Author> {
    authors
        .iter()
        .map(|author| {
            Author::Known(KnownAuthor {
                name: author.name.clone(),
                email: author.email.clone(),
                username: None,
            })
        })
        .collect()
}

pub fn unknown_usernames(authors: &[Author]) -> Vec<String> {
    authors
        .iter()
        .filter_map(|author| match author {
            Author::Known(_) => None,
            Author::Unknown(author) => Some(author.username.clone()),
        })
        .collect()
}

pub fn is_github_hosted(repository: &Repository, remotes: &[Remote]) -> bool {
    repository.github_repository.is_some()
        || remotes.iter().any(|remote| {
            parse_remote(&remote.url)
                .is_some_and(|parsed| parsed.hostname.eq_ignore_ascii_case(DOT_COM_HOST))
        })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RestoredCoAuthors {
    pub description: String,
    pub authors: Vec<Author>,
}

fn trailer_line_value(line: &str) -> Option<&str> {
    let prefix = line.get(..CO_AUTHORED_BY_PREFIX.len())?;
    if !prefix.eq_ignore_ascii_case(CO_AUTHORED_BY_PREFIX) {
        return None;
    }
    let rest = line.get(CO_AUTHORED_BY_PREFIX.len()..)?;
    let mut characters = rest.chars();
    characters.next()?;
    let space = characters.next()?;
    space.is_whitespace().then(|| characters.as_str().trim())
}

fn restored_author(author: &GitAuthor, current: &[Author]) -> Author {
    let existing = current.iter().find_map(|candidate| match candidate {
        Author::Known(known)
            if known.name == author.name
                && known.email == author.email
                && known.username.is_some() =>
        {
            Some(known.clone())
        }
        Author::Known(_) | Author::Unknown(_) => None,
    });
    Author::Known(existing.unwrap_or_else(|| KnownAuthor {
        name: author.name.clone(),
        email: author.email.clone(),
        username: None,
    }))
}

pub fn restore_co_authors(commit: &Commit, current: &[Author]) -> Option<RestoredCoAuthors> {
    let mut pending: Vec<&Trailer> = commit
        .trailers
        .iter()
        .filter(|trailer| trailer.is_co_authored_by())
        .collect();
    if pending.is_empty() {
        return None;
    }
    let mut kept: Vec<&str> = Vec::new();
    let mut extracted: Vec<&Trailer> = Vec::new();
    for line in commit.body.split(LINE_SEPARATOR).rev() {
        let found = trailer_line_value(line.trim_end_matches('\r'))
            .and_then(|value| pending.iter().position(|trailer| trailer.value == value));
        match found {
            Some(index) => extracted.push(pending.remove(index)),
            None => kept.push(line),
        }
    }
    kept.reverse();
    extracted.reverse();
    let authors = extracted
        .iter()
        .filter_map(|trailer| GitAuthor::parse(&trailer.value))
        .map(|author| restored_author(&author, current))
        .collect();
    Some(RestoredCoAuthors {
        description: kept.join("\n").trim().to_owned(),
        authors,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UnknownCoAuthorsTarget {
    Changes,
    Squash(Box<SquashPlan>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnknownCoAuthorsRequest {
    pub usernames: Vec<String>,
    pub target: UnknownCoAuthorsTarget,
}

#[cfg(test)]
mod tests;
