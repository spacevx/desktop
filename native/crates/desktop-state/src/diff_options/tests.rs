use desktop_models::Diff;
use desktop_storage::{Database, preferences};
use futures_lite::future::block_on;

use super::{
    DiffLayout, DiffOptions, HIDE_WHITESPACE_KEY, SIDE_BY_SIDE_KEY, WhitespaceVisibility, load,
    load_changes_diff, save,
};
use crate::{
    ChangesState, PartialSelections, Storage, load_snapshot, test_support::TestRepository,
};

fn storage() -> Storage {
    Storage::new(Database::open_in_memory().unwrap())
}

#[test]
fn defaults_to_a_unified_diff_showing_whitespace() {
    assert_eq!(load(&storage()).unwrap(), DiffOptions::default());
    assert_eq!(DiffOptions::default().layout, DiffLayout::Unified);
    assert_eq!(
        DiffOptions::default().whitespace,
        WhitespaceVisibility::Shown
    );
}

#[test]
fn stores_both_options_under_the_keys_of_the_typescript_app() {
    let storage = storage();
    let options = DiffOptions {
        whitespace: WhitespaceVisibility::Hidden,
        layout: DiffLayout::SideBySide,
    };
    save(&storage, options).unwrap();
    assert_eq!(load(&storage).unwrap(), options);
    let stored = storage
        .run(|database| {
            Ok((
                preferences::get_boolean(database, HIDE_WHITESPACE_KEY)?,
                preferences::get_boolean(database, SIDE_BY_SIDE_KEY)?,
            ))
        })
        .unwrap();
    assert_eq!(stored, (Some(true), Some(true)));
}

#[test]
fn hides_whitespace_only_changes_when_asked() {
    let test = TestRepository::empty();
    test.write("spaces.txt", "a\nb\n");
    test.commit_all("initial");
    test.write("spaces.txt", "a  \nb\n");
    let snapshot = block_on(load_snapshot(&test.git, &test.repository)).unwrap();
    let mut changes = ChangesState::default();
    changes.update_from_status(
        &snapshot.status.unwrap().working_directory,
        PartialSelections::Keep,
    );
    let file = changes.selected_file().unwrap();
    let load = |whitespace| {
        block_on(load_changes_diff(
            &test.git,
            &test.repository,
            file,
            whitespace,
        ))
        .unwrap()
    };
    let shown = load(WhitespaceVisibility::Shown);
    assert!(shown.as_text().is_some_and(|text| !text.hunks.is_empty()));
    let hidden = load(WhitespaceVisibility::Hidden);
    assert!(matches!(hidden, Diff::Text(hidden_text) if hidden_text.hunks.is_empty()));
}
