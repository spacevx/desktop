use std::sync::LazyLock;

use desktop_models::{AheadBehind, CommitSha};
use regex::Regex;

use crate::status_parser::StatusHeader;

const TIP: &str = r"^branch\.oid ([a-f0-9]+)$";
const HEAD: &str = r"^branch[^\n\r\u{2028}\u{2029}]head ([^\n\r\u{2028}\u{2029}]*)";
const UPSTREAM: &str = r"^branch[^\n\r\u{2028}\u{2029}]upstream ([^\n\r\u{2028}\u{2029}]*)";
const AHEAD_BEHIND: &str = r"^branch[^\n\r\u{2028}\u{2029}]ab \+([0-9]+) -([0-9]+)$";
const DETACHED_HEAD: &str = "(detached)";

static TIP_MATCHER: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(TIP).ok());
static HEAD_MATCHER: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(HEAD).ok());
static UPSTREAM_MATCHER: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(UPSTREAM).ok());
static AHEAD_BEHIND_MATCHER: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(AHEAD_BEHIND).ok());

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct StatusHeaders {
    pub(crate) current_branch: Option<String>,
    pub(crate) current_upstream_branch: Option<String>,
    pub(crate) current_tip: Option<CommitSha>,
    pub(crate) branch_ahead_behind: Option<AheadBehind>,
}

fn groups<'a>(matcher: &LazyLock<Option<Regex>>, value: &'a str) -> Option<[&'a str; 2]> {
    let captures = matcher.as_ref()?.captures(value)?;
    let group = |index| captures.get(index).map_or("", |group| group.as_str());
    Some([group(1), group(2)])
}

fn parse_ahead_behind([ahead, behind]: [&str; 2]) -> Option<AheadBehind> {
    Some(AheadBehind {
        ahead: ahead.parse().ok()?,
        behind: behind.parse().ok()?,
    })
}

impl StatusHeaders {
    pub(crate) fn parse<'a>(headers: impl IntoIterator<Item = &'a StatusHeader>) -> Self {
        let mut parsed = Self::default();
        for header in headers {
            parsed.apply(&header.value);
        }
        parsed
    }

    fn apply(&mut self, value: &str) {
        if let Some([tip, _]) = groups(&TIP_MATCHER, value) {
            self.current_tip = CommitSha::new(tip).ok();
        } else if let Some([head, _]) = groups(&HEAD_MATCHER, value) {
            if head != DETACHED_HEAD {
                self.current_branch = Some(head.to_owned());
            }
        } else if let Some([upstream, _]) = groups(&UPSTREAM_MATCHER, value) {
            self.current_upstream_branch = Some(upstream.to_owned());
        } else if let Some(counts) = groups(&AHEAD_BEHIND_MATCHER, value)
            && let Some(ahead_behind) = parse_ahead_behind(counts)
        {
            self.branch_ahead_behind = Some(ahead_behind);
        }
    }
}

#[cfg(test)]
mod tests {
    use desktop_models::AheadBehind;

    use super::StatusHeaders;
    use crate::status_parser::StatusHeader;

    fn parse(values: &[&str]) -> StatusHeaders {
        let headers: Vec<StatusHeader> = values
            .iter()
            .map(|value| StatusHeader {
                value: (*value).to_owned(),
            })
            .collect();
        StatusHeaders::parse(&headers)
    }

    #[test]
    fn reads_the_branch_its_tip_and_its_upstream() {
        let headers = parse(&[
            "branch.oid 2de0487c2d3e977f5f560b746833f9d7f9a054fd",
            "branch.head master",
            "branch.upstream origin/master",
            "branch.ab +1 -20",
        ]);
        assert_eq!(
            headers.current_tip.unwrap().as_str(),
            "2de0487c2d3e977f5f560b746833f9d7f9a054fd"
        );
        assert_eq!(headers.current_branch.as_deref(), Some("master"));
        assert_eq!(
            headers.current_upstream_branch.as_deref(),
            Some("origin/master")
        );
        assert_eq!(
            headers.branch_ahead_behind,
            Some(AheadBehind {
                ahead: 1,
                behind: 20
            })
        );
    }

    #[test]
    fn ignores_an_unborn_tip_and_a_detached_head() {
        let headers = parse(&["branch.oid (initial)", "branch.head (detached)"]);
        assert_eq!(headers, StatusHeaders::default());
    }

    #[test]
    fn ignores_malformed_counts_and_unknown_headers() {
        let headers = parse(&["branch.ab +1 -x", "branch.ab 1 2", "stash 3"]);
        assert_eq!(headers, StatusHeaders::default());
    }
}
