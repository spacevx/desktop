use desktop_models::{AppFileStatus, AppFileStatusDetail, AppFileStatusKind, SubmoduleStatus};

use super::{ChangesetData, get_changed_files, parse_raw_log_with_numstat};
use crate::test_support::{TestRepository, block_on, fixture_repository, git};

fn changed_files(repository: &TestRepository, sha: &str) -> ChangesetData {
    block_on(get_changed_files(&git(), &repository.repository, sha)).unwrap()
}

fn renamed(old_path: &str, includes_modifications: bool) -> AppFileStatus {
    AppFileStatus::new(AppFileStatusDetail::Renamed {
        old_path: old_path.to_owned(),
        includes_modifications,
    })
}

fn copied(old_path: &str) -> AppFileStatus {
    AppFileStatus::new(AppFileStatusDetail::Copied {
        old_path: old_path.to_owned(),
        includes_modifications: false,
    })
}

fn parse(stdout: &str) -> ChangesetData {
    parse_raw_log_with_numstat(stdout, "sha", "sha^").unwrap()
}

#[test]
fn loads_the_files_changed_in_the_commit() {
    let repository = fixture_repository("test-repo-with-tags");
    let sha = "7cd6640e5b6ca8dbfd0b33d0281ebe702127079c";

    let changeset = changed_files(&repository, sha);
    assert_eq!(changeset.files.len(), 1);
    assert_eq!(changeset.files[0].path, "README.md");
    assert_eq!(changeset.files[0].kind(), AppFileStatusKind::New);
    assert_eq!(changeset.files[0].commitish, sha);
    assert_eq!(changeset.files[0].parent_commitish, format!("{sha}^"));
}

#[test]
fn detects_renames() {
    let repository = fixture_repository("rename-history-detection");

    let first = changed_files(&repository, "55bdecb");
    assert_eq!(first.files.len(), 1);
    assert_eq!(first.files[0].path, "NEWER.md");
    assert_eq!(first.files[0].status, renamed("NEW.md", true));

    let second = changed_files(&repository, "c898ca8");
    assert_eq!(second.files.len(), 1);
    assert_eq!(second.files[0].path, "NEW.md");
    assert_eq!(second.files[0].status, renamed("OLD.md", false));
}

#[test]
fn detects_copies() {
    let repository = fixture_repository("copies-history-detection");
    repository.git(&["config", "--local", "diff.renames", "copies"]);

    let changeset = changed_files(&repository, "a500bf415");
    assert_eq!(changeset.files.len(), 2);
    assert_eq!(changeset.files[0].path, "duplicate-with-edits.md");
    assert_eq!(changeset.files[0].status, copied("initial.md"));
    assert_eq!(changeset.files[1].path, "duplicate.md");
    assert_eq!(changeset.files[1].status, copied("initial.md"));
}

#[test]
fn handles_commit_when_head_exists_on_disk() {
    let repository = fixture_repository("test-repo-with-tags");

    let changeset = changed_files(&repository, "HEAD");
    assert_eq!(changeset.files.len(), 1);
    assert_eq!(changeset.files[0].path, "README.md");
    assert_eq!(changeset.files[0].kind(), AppFileStatusKind::Modified);
}

#[test]
fn detects_submodule_changes_within_commits() {
    let repository = fixture_repository("submodule-basic-setup");

    let changeset = changed_files(&repository, "HEAD");
    assert_eq!(changeset.files.len(), 2);
    assert_eq!(changeset.files[1].path, "foo/submodule");
    assert_eq!(
        changeset.files[1].status.submodule_status,
        Some(SubmoduleStatus::default())
    );
    assert_eq!(changeset.files[0].status.submodule_status, None);
    assert_eq!((changeset.lines_added, changeset.lines_deleted), (4, 0));
}

#[test]
fn sums_line_counts_and_ignores_binary_markers() {
    let changeset = parse(concat!(
        ":100644 100644 5716ca5 db3c77d M\0a.md\0",
        ":000000 100644 0000000 28096ea A\0image.png\0",
        ":100644 000000 0835e4f 0000000 D\0gone.md\0",
        "3\t1\ta.md\0-\t-\timage.png\00\t12\tgone.md\0",
    ));
    let kinds: Vec<_> = changeset
        .files
        .iter()
        .map(desktop_models::CommittedFileChange::kind)
        .collect();
    assert_eq!(
        kinds,
        [
            AppFileStatusKind::Modified,
            AppFileStatusKind::New,
            AppFileStatusKind::Deleted
        ]
    );
    assert_eq!((changeset.lines_added, changeset.lines_deleted), (3, 13));
    assert_eq!(parse(""), ChangesetData::default());
}

#[test]
fn skips_the_path_fields_of_renamed_and_copied_numstat_entries() {
    let changeset = parse(concat!(
        ":100644 100644 5716ca5 db3c77d R087\0old.md\0new.md\0",
        ":100644 100644 5716ca5 5716ca5 C100\0source.md\0copy.md\0",
        ":100644 100644 0835e4f 28096ea M\0last.md\0",
        "2\t1\t\0old.md\0new.md\00\t0\t\0source.md\0copy.md\04\t0\tlast.md\0",
    ));
    assert_eq!(changeset.files.len(), 3);
    assert_eq!(changeset.files[0].path, "new.md");
    assert_eq!(changeset.files[0].status, renamed("old.md", true));
    assert_eq!(changeset.files[1].path, "copy.md");
    assert_eq!(changeset.files[1].status, copied("source.md"));
    assert_eq!((changeset.lines_added, changeset.lines_deleted), (6, 1));
}

#[test]
fn maps_unknown_statuses_to_modified_and_flags_submodule_commit_changes() {
    let changeset = parse(concat!(
        ":100644 120000 5716ca5 db3c77d T\0link\0",
        ":160000 160000 5716ca5 db3c77d M\0vendor/lib\0",
        ":160000 000000 5716ca5 0000000 D\0vendor/old\0",
        ":100644 100644 5716ca5 db3c77d R100\0a.md\0b.md\0",
    ));
    let files = &changeset.files;
    assert_eq!(files[0].kind(), AppFileStatusKind::Modified);
    assert_eq!(files[0].status.submodule_status, None);
    let commit_changed = SubmoduleStatus {
        has_commit_changed: true,
        ..SubmoduleStatus::default()
    };
    assert_eq!(files[1].status.submodule_status, Some(commit_changed));
    assert_eq!(
        files[2].status.submodule_status,
        Some(SubmoduleStatus::default())
    );
    assert_eq!(files[3].status, renamed("a.md", false));
}

#[test]
fn rejects_malformed_output() {
    for stdout in [
        "not a numstat line\0",
        "1\t2\tfile.md\0",
        ":100644\0file.md\0",
        "1\tx\tfile.md\0",
    ] {
        assert!(
            parse_raw_log_with_numstat(stdout, "sha", "sha^").is_err(),
            "{stdout:?}"
        );
    }
}
