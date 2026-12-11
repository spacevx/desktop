use std::sync::LazyLock;

use regex::Regex;

const INVALID_CHARACTERS: &str = r#"[\x00-\x20\x7F~^:?*\[\\|"<>]+|@\{|\.\.+|^\.|\.$|\.lock$|/$"#;
const LEADING_SIGNS: &str = r"^[-+]*";
const REPLACEMENT: &str = "-";

static INVALID: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(INVALID_CHARACTERS).ok());
static LEADING: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(LEADING_SIGNS).ok());

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RefNameNotice {
    Valid,
    Sanitized(String),
    Invalid(String),
}

pub fn sanitized_ref_name(name: &str) -> String {
    let replaced = INVALID.as_ref().map_or_else(
        || name.to_owned(),
        |pattern| pattern.replace_all(name, REPLACEMENT).into_owned(),
    );
    match LEADING.as_ref() {
        Some(pattern) => pattern.replace(&replaced, "").into_owned(),
        None => replaced,
    }
}

pub fn has_invalid_ref_characters(name: &str) -> bool {
    INVALID
        .as_ref()
        .is_some_and(|pattern| pattern.is_match(name))
}

pub fn ref_name_notice(proposed: &str) -> RefNameNotice {
    let sanitized = sanitized_ref_name(proposed);
    if sanitized == proposed {
        RefNameNotice::Valid
    } else if sanitized.is_empty() {
        RefNameNotice::Invalid(proposed.to_owned())
    } else {
        RefNameNotice::Sanitized(sanitized)
    }
}

#[cfg(test)]
mod tests {
    use super::{RefNameNotice, has_invalid_ref_characters, ref_name_notice, sanitized_ref_name};

    #[test]
    fn leaves_a_good_branch_name_alone() {
        assert_eq!(sanitized_ref_name("this-is/fine"), "this-is/fine");
    }

    #[test]
    fn replaces_invalid_characters_with_dashes() {
        assert_eq!(
            sanitized_ref_name(".this..is\\not fine:yo?|is-it"),
            "this-is-not-fine-yo-is-it"
        );
    }

    #[test]
    fn does_not_allow_a_trailing_slash() {
        assert_eq!(sanitized_ref_name("hello/"), "hello-");
    }

    #[test]
    fn does_not_allow_a_leading_plus_or_minus() {
        assert_eq!(
            sanitized_ref_name("++but-can-still-keep-the-rest"),
            "but-can-still-keep-the-rest"
        );
        assert_eq!(
            sanitized_ref_name("--but-can-still-keep-the-rest"),
            "but-can-still-keep-the-rest"
        );
    }

    #[test]
    fn does_not_allow_a_trailing_lock() {
        assert_eq!(sanitized_ref_name("foo.lock.lock"), "foo.lock-");
    }

    #[test]
    fn replaces_newlines_with_a_dash() {
        assert_eq!(sanitized_ref_name("hello\r\nworld"), "hello-world");
    }

    #[test]
    fn removes_the_starting_dot() {
        assert_eq!(
            sanitized_ref_name(".first.dot.is.not.ok"),
            "first.dot.is.not.ok"
        );
    }

    #[test]
    fn allows_double_dashes_after_the_first_character() {
        assert_eq!(sanitized_ref_name("branch--name"), "branch--name");
    }

    #[test]
    fn detects_invalid_names_consistently() {
        for name in [
            "bad branch",
            "bad~branch",
            "bad..branch",
            "bad.lock",
            "bad/",
        ] {
            for _ in 0..4 {
                assert!(has_invalid_ref_characters(name));
            }
        }
        for name in ["main", "feature/test", "release-3.6.7"] {
            assert!(!has_invalid_ref_characters(name));
        }
    }

    #[test]
    fn describes_the_sanitized_value() {
        assert_eq!(ref_name_notice("feature"), RefNameNotice::Valid);
        assert_eq!(
            ref_name_notice("my feature"),
            RefNameNotice::Sanitized("my-feature".to_owned())
        );
        assert_eq!(
            ref_name_notice("--"),
            RefNameNotice::Invalid("--".to_owned())
        );
        assert_eq!(ref_name_notice(""), RefNameNotice::Valid);
    }

    #[test]
    fn sanitizes_the_names_worktrees_propose() {
        assert_eq!(sanitized_ref_name("feature/toolbar-2"), "feature/toolbar-2");
        assert_eq!(sanitized_ref_name("my new  branch"), "my-new-branch");
        assert_eq!(sanitized_ref_name("a~b^c:d?e*f[g\\h"), "a-b-c-d-e-f-g-h");
        assert_eq!(sanitized_ref_name("quote\"pipe|<x>"), "quote-pipe-x-");
        assert_eq!(sanitized_ref_name("a..b"), "a-b");
        assert_eq!(sanitized_ref_name("a@{b"), "a-b");
        assert_eq!(sanitized_ref_name(".hidden"), "hidden");
        assert_eq!(sanitized_ref_name("ends."), "ends-");
        assert_eq!(sanitized_ref_name("branch.lock"), "branch-");
        assert_eq!(sanitized_ref_name("--+x"), "x");
        assert_eq!(sanitized_ref_name("   "), "");
    }
}
