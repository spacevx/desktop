use std::path::Path;

use super::{clone_with, create_empty_bare_repository};
use crate::{
    EnvironmentMap, Git, GitError,
    clone::allowed_protocols,
    test_support::{TestRepository, empty_directory, empty_repository, git, make_commit},
};

const UNSUPPORTED_PROTOCOLS: [&str; 2] = ["ext", "ext.exe"];
const REWRITTEN_URL: &str = "desktop-clone-test:";

fn file_url(path: &Path) -> String {
    let encoded: String = path
        .to_string_lossy()
        .replace('\\', "/")
        .bytes()
        .map(|byte| {
            if byte.is_ascii_alphanumeric() || b"-._~/:".contains(&byte) {
                char::from(byte).to_string()
            } else {
                format!("%{byte:02X}")
            }
        })
        .collect();
    format!("file:///{encoded}")
}

fn rewriting_git(protocol: &str, rewritten: &str) -> Git {
    git().with_variable(
        "GIT_CONFIG_PARAMETERS",
        format!("'protocol.{protocol}.allow=always' 'url.{protocol}::.insteadOf={rewritten}'"),
    )
}

fn stderr_of(result: Result<(), GitError>) -> String {
    let error = result.unwrap_err();
    error.failure().unwrap().output.stderr_text().into_owned()
}

fn assert_transport_rejected(result: Result<(), GitError>, protocol: &str) {
    let stderr = stderr_of(result);
    assert!(
        stderr.contains(&format!("transport '{protocol}' not allowed")),
        "{stderr}"
    );
}

#[test]
fn filters_unsupported_protocols_out_of_the_inherited_allow_list() {
    let mut environment = EnvironmentMap::default();
    assert_eq!(allowed_protocols(&environment), None);
    for (inherited, expected) in [
        ("ext:ext.exe:file", "file"),
        ("ext:ext.exe", ""),
        ("", ""),
        ("https:ext:ssh", "https:ssh"),
    ] {
        environment.set("GIT_ALLOW_PROTOCOL", inherited);
        assert_eq!(allowed_protocols(&environment).as_deref(), Some(expected));
    }
}

#[test]
fn rejects_unsupported_urls_before_creating_the_destination() {
    for protocol in UNSUPPORTED_PROTOCOLS {
        let parent = empty_directory();
        let destination = parent.path().join("cloned");

        let error = clone_with(&git(), None, &format!("{protocol}::"), &destination).unwrap_err();

        let expected =
            format!("The \"{protocol}\" transport is not supported for cloning in GitHub Desktop.");
        assert!(matches!(error, GitError::Environment(message) if message == expected));
        assert!(!destination.exists());
    }
}

#[test]
fn rejects_rewrites_to_unsupported_protocols() {
    for protocol in UNSUPPORTED_PROTOCOLS {
        for allowed in [None, Some("ext:ext.exe:file"), Some("ext:ext.exe")] {
            let parent = empty_directory();
            let destination = parent.path().join("cloned");
            let git = rewriting_git(protocol, REWRITTEN_URL);

            let result = clone_with(&git, allowed, REWRITTEN_URL, &destination);

            assert_transport_rejected(result, protocol);
        }
    }
}

#[test]
fn leaves_transport_selection_to_git() {
    for (url, protocol) in [
        ("https://example.com/owner/repo.git", "https"),
        ("https://[::1]/owner/repo.git", "https"),
        ("ssh://git@[::1]/owner/repo.git", "ssh"),
        ("git@example.com:owner/repo.git", "ssh"),
        ("git://example.com/owner/repo.git", "git"),
        ("desktop-test-helper::", "desktop-test-helper"),
    ] {
        let parent = empty_directory();
        let destination = parent.path().join("cloned");

        let result = clone_with(&git(), Some(""), url, &destination);

        assert_transport_rejected(result, protocol);
    }
}

#[test]
fn preserves_file_clones() {
    for allowed in [None, Some("ext:file:ext.exe")] {
        let (_parent, source) = create_empty_bare_repository();
        let parent = empty_directory();
        let destination = parent.path().join("cloned");

        clone_with(&git(), allowed, &file_url(&source), &destination).unwrap();

        assert!(destination.join(".git").exists());
    }
}

#[test]
fn preserves_file_restrictions() {
    for allowed in ["", "https", "ext:ext.exe"] {
        let (_parent, source) = create_empty_bare_repository();
        let parent = empty_directory();
        let destination = parent.path().join("cloned");

        let result = clone_with(&git(), Some(allowed), &file_url(&source), &destination);

        assert_transport_rejected(result, "file");
    }
}

fn source_with_submodule() -> (TestRepository, TestRepository, String) {
    let submodule = empty_repository();
    make_commit(&submodule, &[("README.md", "submodule")], "");
    let submodule_url = file_url(submodule.path());
    let source = empty_repository();
    source.git(&[
        "-c",
        "protocol.file.allow=always",
        "submodule",
        "add",
        "--",
        &submodule_url,
        "module",
    ]);
    make_commit(&source, &[], "");
    (source, submodule, submodule_url)
}

#[test]
fn preserves_the_recursive_file_policy() {
    for allowed in [None, Some("file:ext:ext.exe")] {
        let (source, _submodule, _submodule_url) = source_with_submodule();
        let parent = empty_directory();
        let destination = parent.path().join("cloned");

        let result = clone_with(&git(), allowed, &source.path_text(), &destination);

        if allowed.is_some() {
            result.unwrap();
            assert!(destination.join("module").join("README.md").exists());
        } else {
            assert_transport_rejected(result, "file");
        }
    }
}

#[test]
fn preserves_the_recursive_policy_for_unsupported_protocols() {
    for protocol in UNSUPPORTED_PROTOCOLS {
        let (source, _submodule, submodule_url) = source_with_submodule();
        let parent = empty_directory();
        let destination = parent.path().join("cloned");
        let git = rewriting_git(protocol, &submodule_url);

        let result = clone_with(
            &git,
            Some("file:ext:ext.exe"),
            &source.path_text(),
            &destination,
        );

        assert_transport_rejected(result, protocol);
    }
}
