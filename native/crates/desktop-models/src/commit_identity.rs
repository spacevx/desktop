use std::{
    fmt,
    time::{Duration, SystemTime},
};

use crate::ModelError;

const MINUTES_PER_HOUR: i32 = 60;
const TIME_ZONE_DIGITS: usize = 4;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct CommitIdentity {
    pub name: String,
    pub email: String,
    pub date: SystemTime,
    pub time_zone_offset_minutes: i32,
}

impl CommitIdentity {
    pub fn parse(identity: &str) -> Result<Self, ModelError> {
        Self::parse_parts(identity).ok_or_else(|| ModelError::InvalidIdentity(identity.to_owned()))
    }

    fn parse_parts(identity: &str) -> Option<Self> {
        identity
            .match_indices(" <")
            .find_map(|(name_end, opening)| {
                let name = identity.get(..name_end)?;
                let rest = identity.get(name_end + opening.len()..)?;
                rest.match_indices("> ").find_map(|(email_end, closing)| {
                    let email = rest.get(..email_end)?;
                    let (date, offset) = parse_date(rest.get(email_end + closing.len()..)?)?;
                    Some(Self {
                        name: name.to_owned(),
                        email: email.to_owned(),
                        date,
                        time_zone_offset_minutes: offset,
                    })
                })
            })
    }
}

fn parse_date(text: &str) -> Option<(SystemTime, i32)> {
    let (seconds, zone) = text.split_once(' ')?;
    let seconds: u64 = seconds.parse().ok()?;
    let date = SystemTime::UNIX_EPOCH.checked_add(Duration::from_secs(seconds))?;
    Some((date, parse_time_zone(zone)?))
}

fn parse_time_zone(zone: &str) -> Option<i32> {
    let (sign, digits) = match zone.strip_prefix('-') {
        Some(digits) => (-1, digits),
        None => (1, zone.strip_prefix('+').unwrap_or(zone)),
    };
    let digits = digits.get(..TIME_ZONE_DIGITS)?;
    if !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let (hours, minutes) = digits.split_at_checked(2)?;
    let hours: i32 = hours.parse().ok()?;
    let minutes: i32 = minutes.parse().ok()?;
    Some(sign * (hours * MINUTES_PER_HOUR + minutes))
}

impl fmt::Display for CommitIdentity {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{} <{}>", self.name, self.email)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct GitAuthor {
    pub name: String,
    pub email: String,
}

impl GitAuthor {
    pub fn parse(name_and_address: &str) -> Option<Self> {
        let (name, rest) = name_and_address.split_once('<')?;
        let (email, _) = rest.split_once('>')?;
        let trimmed = name.trim_end();
        if trimmed.len() == name.len() {
            return None;
        }
        Some(Self {
            name: trimmed.to_owned(),
            email: email.to_owned(),
        })
    }
}

impl fmt::Display for GitAuthor {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{} <{}>", self.name, self.email)
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, SystemTime};

    use super::{CommitIdentity, GitAuthor};

    #[test]
    fn parses_an_identity_with_a_negative_offset() {
        let identity =
            CommitIdentity::parse("Markus Olsson <markus@github.com> 1475670580 -0230").unwrap();
        assert_eq!(identity.name, "Markus Olsson");
        assert_eq!(identity.email, "markus@github.com");
        assert_eq!(
            identity.date,
            SystemTime::UNIX_EPOCH + Duration::from_secs(1_475_670_580)
        );
        assert_eq!(identity.time_zone_offset_minutes, -150);
    }

    #[test]
    fn parses_an_email_that_is_not_an_address() {
        let identity =
            CommitIdentity::parse("Markus Olsson <Markus Olsson> 1475670580 +0200").unwrap();
        assert_eq!(identity.name, "Markus Olsson");
        assert_eq!(identity.email, "Markus Olsson");
        assert_eq!(identity.time_zone_offset_minutes, 120);
    }

    #[test]
    fn parses_a_broken_email() {
        let identity =
            CommitIdentity::parse("Markus Olsson <Markus >Olsson> 1475670580 +0200").unwrap();
        assert_eq!(identity.name, "Markus Olsson");
        assert_eq!(identity.email, "Markus >Olsson");
    }

    #[test]
    fn rejects_an_identity_without_a_date() {
        assert!(CommitIdentity::parse("Markus Olsson <markus@github.com>").is_err());
    }

    #[test]
    fn parses_a_co_author() {
        let author = GitAuthor::parse("Mona Lisa <mona@github.com>").unwrap();
        assert_eq!(author.to_string(), "Mona Lisa <mona@github.com>");
        assert_eq!(GitAuthor::parse("mona@github.com"), None);
    }
}
