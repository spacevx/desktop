use std::path::Path;

use desktop_models::{
    AppFileStatus, AppFileStatusDetail, Diff, DiffSelection, InitialSelection, TextDiff,
    WorkingDirectoryFileChange,
};

use crate::{
    GitCommand, GitOutput, WhitespaceChanges, get_working_directory_diff,
    test_support::{TestRepository, block_on, empty_repository, git},
};

const TOLERATED_EXIT_CODES: [i32; 3] = [0, 1, 128];
const MISSING_REF_EXIT_CODE: i32 = 128;
const BASE64_ALPHABET: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub(crate) struct History {
    pub(crate) repository: TestRepository,
    pub(crate) base: String,
    pub(crate) tip: String,
}

pub(crate) fn run_git_in(path: &Path, arguments: &[&str]) -> GitOutput {
    let command = GitCommand::new("test", path)
        .args(arguments)
        .success_exit_codes(&TOLERATED_EXIT_CODES);
    block_on(git().run(command)).unwrap()
}

pub(crate) fn run_git(repository: &TestRepository, arguments: &[&str]) -> String {
    repository.git(arguments).stdout_text().trim().to_owned()
}

pub(crate) fn head_sha(repository: &TestRepository) -> String {
    run_git(repository, &["rev-parse", "HEAD"])
}

pub(crate) fn make_commit(
    repository: &TestRepository,
    entries: &[(&str, Option<&str>)],
    message: &str,
) {
    for (path, contents) in entries {
        if let Some(contents) = contents {
            repository.write(path, contents);
            repository.git(&["add", path]);
        } else {
            repository.git(&["rm", path]);
        }
    }
    repository.git(&["commit", "-m", message]);
}

pub(crate) fn switch_to(repository: &TestRepository, branch: &str) {
    let lookup = run_git_in(repository.path(), &["rev-parse", "--verify", branch]);
    if lookup.exit_code == MISSING_REF_EXIT_CODE {
        repository.git(&["checkout", "-b", branch]);
    } else {
        repository.git(&["checkout", branch]);
    }
}

pub(crate) fn update_remote_ref(repository: &TestRepository, name: &str, target: &str) {
    let reference = format!("refs/remotes/--remote/{name}");
    repository.git(&["update-ref", &reference, target]);
}

pub(crate) fn setup_history() -> History {
    let repository = empty_repository();
    make_commit(&repository, &[("file.txt", Some("base\n"))], "base");
    let base = head_sha(&repository);
    update_remote_ref(&repository, "base", &base);
    make_commit(
        &repository,
        &[("file.txt", Some("updated\n"))],
        "matching first",
    );
    make_commit(
        &repository,
        &[("other.txt", Some("other\n"))],
        "matching second",
    );
    let tip = head_sha(&repository);
    update_remote_ref(&repository, "main", &tip);
    History {
        repository,
        base,
        tip,
    }
}

pub(crate) fn status(detail: AppFileStatusDetail) -> AppFileStatus {
    AppFileStatus::new(detail)
}

pub(crate) fn renamed_from(old_path: &str) -> AppFileStatus {
    status(AppFileStatusDetail::Renamed {
        old_path: old_path.to_owned(),
        includes_modifications: false,
    })
}

pub(crate) fn working_directory_change(
    path: &str,
    status: AppFileStatus,
) -> WorkingDirectoryFileChange {
    WorkingDirectoryFileChange::new(
        path.to_owned(),
        status,
        DiffSelection::from_initial_selection(InitialSelection::All),
    )
}

pub(crate) fn working_directory_diff(
    repository: &TestRepository,
    file: &WorkingDirectoryFileChange,
) -> Diff {
    block_on(get_working_directory_diff(
        &git(),
        &repository.repository,
        file,
        WhitespaceChanges::Shown,
    ))
    .unwrap()
}

pub(crate) fn expect_text(diff: Diff) -> TextDiff {
    let Diff::Text(text) = diff else {
        panic!("expected a text diff, got {:?}", diff.kind());
    };
    text
}

pub(crate) fn working_directory_text_diff(
    repository: &TestRepository,
    path: &str,
    detail: AppFileStatusDetail,
) -> TextDiff {
    let file = working_directory_change(path, status(detail));
    expect_text(working_directory_diff(repository, &file))
}

pub(crate) fn base64(bytes: &[u8]) -> String {
    let mut encoded = String::new();
    for chunk in bytes.chunks(3) {
        let mut group = [0_u8; 3];
        group[..chunk.len()].copy_from_slice(chunk);
        let bits = u32::from_be_bytes([0, group[0], group[1], group[2]]);
        for position in 0..4 {
            if position <= chunk.len() {
                let index = (bits >> (18 - 6 * position)) & 0x3f;
                encoded.push(char::from(BASE64_ALPHABET[usize::try_from(index).unwrap()]));
            } else {
                encoded.push('=');
            }
        }
    }
    encoded
}

#[test]
fn encodes_base64_like_node_buffers() {
    assert_eq!(base64(b""), "");
    assert_eq!(base64(b"f"), "Zg==");
    assert_eq!(base64(b"fo"), "Zm8=");
    assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    assert_eq!(base64(&[0xfb, 0xff]), "+/8=");
}
