use std::path::{Path, PathBuf};

use super::{
    repository_full_path, resolved_from, safe_directory_name, sanitized_repository_name,
    unquoted_path,
};

const HOME: &str = r"C:\Users\octocat";
const CURRENT_DIRECTORY: &str = r"D:\work\desktop";

fn resolved(path: &str) -> PathBuf {
    resolved_from(path, Some(Path::new(HOME)), Path::new(CURRENT_DIRECTORY))
}

#[test]
fn leaves_a_good_repository_name_alone() {
    assert_eq!(sanitized_repository_name("this-is-fine"), "this-is-fine");
}

#[test]
fn replaces_invalid_characters_with_dashes() {
    assert_eq!(
        sanitized_repository_name(".this..is\\not fine:yo?|is-it"),
        ".this..is-not-fine-yo--is-it"
    );
}

#[test]
fn replaces_spaces_with_dashes() {
    assert_eq!(
        sanitized_repository_name("repo space name"),
        "repo-space-name"
    );
}

#[test]
fn replaces_an_ending_slash_with_a_dash() {
    assert_eq!(sanitized_repository_name("hello/"), "hello-");
}

#[test]
fn replaces_leading_plus_signs_with_dashes() {
    assert_eq!(
        sanitized_repository_name("++but-can-still-keep-the-rest"),
        "--but-can-still-keep-the-rest"
    );
}

#[test]
fn allows_a_name_to_start_with_a_minus() {
    let name = "--but-can-still-keep-the-rest";
    assert_eq!(sanitized_repository_name(name), name);
}

#[test]
fn replaces_the_slash_of_escaped_newlines_with_a_dash() {
    assert_eq!(
        sanitized_repository_name("hello\\r\\nworld"),
        "hello-r-nworld"
    );
}

#[test]
fn allows_a_name_to_have_dots() {
    let name = ".first.dot.is.ok";
    assert_eq!(sanitized_repository_name(name), name);
}

#[test]
fn allows_double_dashes() {
    let name = "repo--name";
    assert_eq!(sanitized_repository_name(name), name);
}

#[test]
fn replaces_one_emoji_with_one_dash() {
    assert_eq!(
        sanitized_repository_name("hello\u{1f413}world-repo"),
        "hello-world-repo"
    );
}

#[test]
fn replaces_other_astral_characters_with_one_dash_per_code_unit() {
    assert_eq!(sanitized_repository_name("a\u{1f700}b"), "a--b");
    assert_eq!(sanitized_repository_name("caf\u{e9}"), "caf-");
}

#[test]
fn replaces_the_characters_windows_refuses_in_a_directory_name() {
    assert_eq!(safe_directory_name("a<b>c:d\"e|f?g*h"), "a-b-c-d-e-f-g-h");
}

#[test]
fn trims_trailing_whitespace_from_a_directory_name() {
    assert_eq!(safe_directory_name("my repo \t "), "my repo");
    assert_eq!(safe_directory_name("  leading"), "  leading");
}

#[test]
fn keeps_separators_so_a_name_can_create_nested_directories() {
    assert_eq!(safe_directory_name(r"OrgA\RepoB"), r"OrgA\RepoB");
    assert_eq!(
        repository_full_path(r"C:\GitHub", r"OrgA\RepoB"),
        Some(PathBuf::from(r"C:\GitHub\OrgA\RepoB"))
    );
}

#[test]
fn has_no_full_path_until_both_fields_are_filled() {
    assert_eq!(repository_full_path("", "desktop"), None);
    assert_eq!(repository_full_path(r"C:\GitHub", ""), None);
    assert_eq!(repository_full_path(r"C:\GitHub", "   "), None);
}

#[test]
fn joins_the_sanitized_name_to_the_base_path() {
    assert_eq!(
        repository_full_path(r"C:\GitHub", "what? "),
        Some(PathBuf::from(r"C:\GitHub\what-"))
    );
    assert_eq!(
        repository_full_path(r"C:\GitHub\", "desktop"),
        Some(PathBuf::from(r"C:\GitHub\desktop"))
    );
}

#[test]
fn never_lets_the_name_replace_the_base_path() {
    assert_eq!(
        repository_full_path(r"C:\GitHub", r"\desktop"),
        Some(PathBuf::from(r"C:\GitHub\desktop"))
    );
    assert_eq!(
        repository_full_path(r"C:\GitHub\nested", r"..\desktop"),
        Some(PathBuf::from(r"C:\GitHub\desktop"))
    );
}

#[test]
fn removes_one_pair_of_surrounding_quotes() {
    assert_eq!(unquoted_path(r#""C:\my repo""#), r"C:\my repo");
    assert_eq!(unquoted_path(r#""C:\my repo"#), r#""C:\my repo"#);
    assert_eq!(unquoted_path(r"C:\repo"), r"C:\repo");
    assert_eq!(unquoted_path("\""), "\"");
}

#[test]
fn resolves_an_absolute_path_to_its_normal_form() {
    assert_eq!(
        resolved(r"C:\GitHub\.\nested\..\desktop"),
        PathBuf::from(r"C:\GitHub\desktop")
    );
    assert_eq!(
        resolved(r#""C:\GitHub\desktop""#),
        PathBuf::from(r"C:\GitHub\desktop")
    );
}

#[test]
fn resolves_the_home_shortcut() {
    assert_eq!(resolved("~"), PathBuf::from(HOME));
    assert_eq!(
        resolved(r"~\GitHub\desktop"),
        PathBuf::from(r"C:\Users\octocat\GitHub\desktop")
    );
    assert_eq!(resolved("~desktop"), PathBuf::from(r"D:\~desktop"));
}

#[test]
fn resolves_a_relative_path_from_the_root_of_the_current_drive() {
    assert_eq!(resolved("desktop"), PathBuf::from(r"D:\desktop"));
    assert_eq!(
        resolved(r"\GitHub\desktop"),
        PathBuf::from(r"D:\GitHub\desktop")
    );
}
