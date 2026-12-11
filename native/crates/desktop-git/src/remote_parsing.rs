use std::sync::LazyLock;

use regex::Regex;

const GIT_SUFFIX: &str = ".git";
const PATH_SEPARATORS: [char; 3] = ['/', '\\', ':'];
const TRAVERSAL_SEGMENTS: [&str; 2] = ["..", "."];
const SHORTCUT_SEPARATOR: char = '/';
const ANY: &str = r"[^\n\r\u{2028}\u{2029}]";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GitProtocol {
    Ssh,
    Https,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct GitRemoteUrl {
    pub protocol: GitProtocol,
    pub hostname: String,
    pub owner: String,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct RepositoryIdentifier {
    pub hostname: Option<String>,
    pub owner: String,
    pub name: String,
}

fn remote_patterns() -> [(GitProtocol, String); 5] {
    [
        (
            GitProtocol::Https,
            format!(r"^https?://(?:{ANY}+@)?({ANY}+)/([^/]+)/([^/]+?)(?:/|\.git/?)?$"),
        ),
        (
            GitProtocol::Ssh,
            format!(r"^git@({ANY}+):([^/]+)/([^/]+?)(?:/|\.git)?$"),
        ),
        (
            GitProtocol::Ssh,
            format!(r"^(?:{ANY}+)@({ANY}+\.ghe\.com):([^/]+)/([^/]+?)(?:/|\.git)?$"),
        ),
        (
            GitProtocol::Ssh,
            format!(r"^git:({ANY}+)/([^/]+)/([^/]+?)(?:/|\.git)?$"),
        ),
        (
            GitProtocol::Ssh,
            format!(r"^ssh://git@({ANY}+)/({ANY}+)/({ANY}+?)(?:/|\.git)?$"),
        ),
    ]
}

static REMOTE_EXPRESSIONS: LazyLock<Vec<(GitProtocol, Regex)>> = LazyLock::new(|| {
    remote_patterns()
        .into_iter()
        .filter_map(|(protocol, pattern)| Some((protocol, Regex::new(&pattern).ok()?)))
        .collect()
});

pub fn parse_remote(url: &str) -> Option<GitRemoteUrl> {
    REMOTE_EXPRESSIONS
        .iter()
        .find_map(|(protocol, expression)| {
            let captures = expression.captures(url)?;
            Some(GitRemoteUrl {
                protocol: *protocol,
                hostname: captures.get(1)?.as_str().to_owned(),
                owner: captures.get(2)?.as_str().to_owned(),
                name: captures.get(3)?.as_str().to_owned(),
            })
        })
}

pub fn sanitize_clone_name(name: &str) -> Option<&str> {
    let last_component = name
        .rsplit(PATH_SEPARATORS)
        .find(|component| !component.is_empty())?;
    let last_component = last_component
        .strip_suffix(GIT_SUFFIX)
        .unwrap_or(last_component);
    let is_usable = !last_component.is_empty() && !TRAVERSAL_SEGMENTS.contains(&last_component);
    is_usable.then_some(last_component)
}

pub fn parse_repository_identifier(url: &str) -> Option<RepositoryIdentifier> {
    if let Some(parsed) = parse_remote(url)
        && !parsed.owner.is_empty()
        && !parsed.name.is_empty()
    {
        return Some(RepositoryIdentifier {
            hostname: Some(parsed.hostname),
            owner: parsed.owner,
            name: parsed.name,
        });
    }
    let (owner, name) = url.split_once(SHORTCUT_SEPARATOR)?;
    let is_shortcut = !owner.is_empty() && !name.is_empty() && !name.contains(SHORTCUT_SEPARATOR);
    is_shortcut.then(|| RepositoryIdentifier {
        hostname: None,
        owner: owner.to_owned(),
        name: name.to_owned(),
    })
}

#[cfg(test)]
mod tests;
