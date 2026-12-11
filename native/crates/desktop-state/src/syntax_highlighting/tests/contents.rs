use desktop_models::{
    AppFileStatus, AppFileStatusDetail, CommittedFileChange, DiffSelection, InitialSelection,
    WorkingDirectoryFileChange,
};
use futures_lite::future::block_on;

use crate::{
    syntax_highlighting::{
        HighlightContents, load_committed_highlight_contents, load_highlight_contents,
    },
    test_support::TestRepository,
};

fn change(path: &str, detail: AppFileStatusDetail) -> WorkingDirectoryFileChange {
    WorkingDirectoryFileChange::new(
        path.to_owned(),
        AppFileStatus::new(detail),
        DiffSelection::from_initial_selection(InitialSelection::All),
    )
}

fn load(test: &TestRepository, file: &WorkingDirectoryFileChange) -> HighlightContents {
    block_on(load_highlight_contents(&test.git, &test.repository, file))
}

fn committed() -> TestRepository {
    let test = TestRepository::empty();
    test.write("src/main.rs", "fn main() {}\n");
    test.write("old.rs", "const A: u8 = 1;\n");
    test.commit_all("Initial commit");
    test
}

#[test]
fn reads_the_committed_and_the_working_directory_versions() {
    let test = committed();
    test.write("src/main.rs", "fn main() { run(); }\n");
    let contents = load(&test, &change("src/main.rs", AppFileStatusDetail::Modified));
    assert_eq!(contents.old.as_deref(), Some("fn main() {}\n"));
    assert_eq!(contents.new.as_deref(), Some("fn main() { run(); }\n"));
}

#[test]
fn reads_the_old_version_of_a_renamed_file_from_its_old_path() {
    let test = committed();
    test.run(&["mv", "old.rs", "new.rs"]);
    let renamed = AppFileStatusDetail::Renamed {
        old_path: "old.rs".to_owned(),
        includes_modifications: false,
    };
    let contents = load(&test, &change("new.rs", renamed));
    assert_eq!(contents.old.as_deref(), Some("const A: u8 = 1;\n"));
    assert_eq!(contents.new.as_deref(), Some("const A: u8 = 1;\n"));
}

#[test]
fn skips_the_missing_side_of_new_and_deleted_files() {
    let test = committed();
    test.write("notes.md", "# Notes\n");
    let untracked = load(&test, &change("notes.md", AppFileStatusDetail::Untracked));
    assert_eq!(untracked.old, None);
    assert_eq!(untracked.new.as_deref(), Some("# Notes\n"));
    std::fs::remove_file(test.path().join("old.rs")).unwrap();
    let deleted = load(&test, &change("old.rs", AppFileStatusDetail::Deleted));
    assert_eq!(deleted.old.as_deref(), Some("const A: u8 = 1;\n"));
    assert_eq!(deleted.new, None);
}

#[test]
fn loads_nothing_from_an_unborn_repository() {
    let test = TestRepository::empty();
    let contents = load(&test, &change("a.rs", AppFileStatusDetail::Modified));
    assert_eq!(contents, HighlightContents::default());
}

fn committed_change(path: &str, detail: AppFileStatusDetail) -> CommittedFileChange {
    CommittedFileChange {
        path: path.to_owned(),
        status: AppFileStatus::new(detail),
        commitish: "HEAD".to_owned(),
        parent_commitish: "HEAD^".to_owned(),
    }
}

fn load_committed(test: &TestRepository, file: &CommittedFileChange) -> HighlightContents {
    block_on(load_committed_highlight_contents(
        &test.git,
        &test.repository,
        file,
    ))
}

#[test]
fn reads_both_versions_of_a_committed_file_from_the_commit_and_its_parent() {
    let test = committed();
    test.write("src/main.rs", "fn main() { run(); }\n");
    test.write("src/lib.rs", "pub mod app;\n");
    test.commit_all("Second commit");
    test.write("src/main.rs", "fn main() { work(); }\n");
    let modified = load_committed(
        &test,
        &committed_change("src/main.rs", AppFileStatusDetail::Modified),
    );
    assert_eq!(modified.old.as_deref(), Some("fn main() {}\n"));
    assert_eq!(modified.new.as_deref(), Some("fn main() { run(); }\n"));
    let added = load_committed(
        &test,
        &committed_change("src/lib.rs", AppFileStatusDetail::New),
    );
    assert_eq!(added.old, None);
    assert_eq!(added.new.as_deref(), Some("pub mod app;\n"));
}
