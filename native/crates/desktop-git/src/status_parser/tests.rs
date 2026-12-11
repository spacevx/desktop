use desktop_models::{
    FileEntry, GitStatusEntry, IndexState, OrdinaryChange, SubmoduleStatus, UnmergedEntry,
    UnmergedEntrySummary,
};

use super::{StatusEntry, StatusHeader, StatusItem, map_status, parse_porcelain_status};

const EMPTY_BLOB: &str = "e69de29bb2d1d6434b8b29ae775ad8c2e48c5391";

fn parse(input: &str) -> Vec<StatusItem> {
    parse_porcelain_status(input.as_bytes()).unwrap()
}

fn entries(input: &str) -> Vec<StatusEntry> {
    let items = parse(input);
    let entries: Vec<StatusEntry> = items
        .iter()
        .filter_map(StatusItem::entry)
        .cloned()
        .collect();
    assert_eq!(entries.len(), items.len());
    entries
}

fn headers(input: &str) -> Vec<StatusHeader> {
    let items = parse(input);
    let headers: Vec<StatusHeader> = items
        .iter()
        .filter_map(StatusItem::header)
        .cloned()
        .collect();
    assert_eq!(headers.len(), items.len());
    headers
}

#[test]
fn parses_a_standard_status() {
    let input = [
        format!("1 .D N... 100644 100644 000000 {EMPTY_BLOB} {EMPTY_BLOB} deleted"),
        format!("1 .M N... 100644 100644 100644 {EMPTY_BLOB} {EMPTY_BLOB} modified"),
        "? untracked".to_owned(),
    ]
    .join("\0")
        + "\0";
    let entries = entries(&input);

    assert_eq!(entries.len(), 3);
    assert_eq!(entries[0].status_code, ".D");
    assert_eq!(entries[0].path, "deleted");
    assert_eq!(entries[1].status_code, ".M");
    assert_eq!(entries[1].path, "modified");
    assert_eq!(entries[2].status_code, "??");
    assert_eq!(entries[2].path, "untracked");
}

#[test]
fn parses_renames() {
    let input = [
        "2 R. N... 100644 100644 100644 2de0487c2d3e977f5f560b746833f9d7f9a054fd 2de0487c2d3e977f5f560b746833f9d7f9a054fd R100 new\0old",
        "2 RM N... 100644 100644 100644 a3cba7afce66ef37a228e094273c27141db21f36 a3cba7afce66ef37a228e094273c27141db21f36 R100 to\0from",
    ]
    .join("\0")
        + "\0";
    let entries = entries(&input);

    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].status_code, "R.");
    assert_eq!(entries[0].path, "new");
    assert_eq!(entries[0].old_path.as_deref(), Some("old"));
    assert_eq!(entries[0].rename_or_copy_score, Some(100));
    assert_eq!(entries[1].status_code, "RM");
    assert_eq!(entries[1].path, "to");
    assert_eq!(entries[1].old_path.as_deref(), Some("from"));
}

#[test]
fn ignores_ignored_files() {
    assert_eq!(parse("! foo\0").len(), 0);
}

#[test]
fn parses_status_headers() {
    let input = [
        "# branch.oid 2de0487c2d3e977f5f560b746833f9d7f9a054fd",
        "# branch.head master",
        "# branch.upstream origin/master",
        "# branch.ab +1 -0",
    ]
    .join("\0")
        + "\0";
    let values: Vec<String> = headers(&input)
        .into_iter()
        .map(|header| header.value)
        .collect();

    assert_eq!(
        values,
        [
            "branch.oid 2de0487c2d3e977f5f560b746833f9d7f9a054fd",
            "branch.head master",
            "branch.upstream origin/master",
            "branch.ab +1 -0",
        ]
    );
}

#[test]
fn parses_a_path_which_includes_a_newline() {
    let path =
        "ProjectSID/Images.xcassets/iPhone 67/Status Center/Report X68 Y461\n      /.DS_Store";
    let input = format!(
        "1 D. N... 100644 000000 000000 dc9fb24e86f7445720b39dcb39a7fc0e410d9583 0000000000000000000000000000000000000000 {path}"
    );
    let entries = entries(&input);

    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].path, path);
    assert_eq!(entries[0].status_code, "D.");
}

#[test]
fn parses_a_typechange() {
    let entries = entries(
        "1 .T N... 120000 120000 100755 6165716e8b408ad09b51d1a37aa1ef50e7f84376 6165716e8b408ad09b51d1a37aa1ef50e7f84376 pdf_linux-x64/lib/libQt5Core.so.5",
    );

    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].path, "pdf_linux-x64/lib/libQt5Core.so.5");
    assert_eq!(entries[0].status_code, ".T");
}

#[test]
fn parses_submodule_changes() {
    let entries = entries(&format!(
        "1 .M SCMU 100644 100644 100644 {EMPTY_BLOB} {EMPTY_BLOB} submodule/submodule"
    ));

    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].path, "submodule/submodule");
    assert_eq!(entries[0].submodule_status_code, "SCMU");
}

#[test]
fn parses_unmerged_entries() {
    let entries = entries(&format!(
        "u UU N... 100644 100644 100644 100644 {EMPTY_BLOB} {EMPTY_BLOB} {EMPTY_BLOB} some file\0"
    ));

    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].path, "some file");
    assert_eq!(entries[0].status_code, "UU");
    assert_eq!(entries[0].submodule_status_code, "N...");
}

#[test]
fn rejects_malformed_entries() {
    assert!(parse_porcelain_status(b"1 .M N... not-a-mode\0").is_err());
    assert!(parse_porcelain_status(b"u ZZ N... 1 1 1 1 a a a path\0").is_err());
    let rename_without_old_path =
        format!("2 R. N... 100644 100644 100644 {EMPTY_BLOB} {EMPTY_BLOB} R100 new");
    assert!(parse_porcelain_status(rename_without_old_path.as_bytes()).is_err());
}

#[test]
fn maps_status_codes_to_file_entries() {
    let state = |index, working_tree| IndexState {
        index: Some(index),
        working_tree: Some(working_tree),
        submodule_status: None,
    };
    assert_eq!(
        map_status("??", "????", None),
        FileEntry::Untracked {
            submodule_status: None
        }
    );
    assert_eq!(
        map_status("AM", "N...", None),
        FileEntry::Ordinary {
            change: OrdinaryChange::Added,
            state: state(GitStatusEntry::Added, GitStatusEntry::Modified),
        }
    );
    assert_eq!(
        map_status("RM", "N...", Some(90)),
        FileEntry::Renamed {
            state: state(GitStatusEntry::Renamed, GitStatusEntry::Modified),
            score: Some(90),
        }
    );
    assert_eq!(
        map_status("C.", "N...", Some(90)),
        FileEntry::Copied {
            state: state(GitStatusEntry::Copied, GitStatusEntry::Unchanged),
            score: None,
        }
    );
    assert_eq!(
        map_status("UD", "N...", None),
        FileEntry::Conflicted(UnmergedEntry::new(
            UnmergedEntrySummary::DeletedByThem,
            None
        ))
    );
}

#[test]
fn maps_submodule_codes_and_falls_back_to_a_modified_entry() {
    let submodule_status = Some(SubmoduleStatus {
        has_commit_changed: true,
        has_modified_changes: false,
        has_untracked_changes: true,
    });
    assert_eq!(
        map_status(".T", "SC.U", None),
        FileEntry::Ordinary {
            change: OrdinaryChange::Modified,
            state: IndexState {
                index: None,
                working_tree: None,
                submodule_status,
            },
        }
    );
}
