use std::{collections::BTreeSet, ops::Range};

use desktop_models::{
    AppFileStatus, AppFileStatusDetail, DiffSelection, IncludeAllState, InitialSelection,
    WorkingDirectoryFileChange,
};

use super::{
    ChangesFilterVisibility, FileFilterOption, FileListFilter, FilteredFiles, PathMatch,
    committed_file_count, filter_files, filtered_include_state, is_committing_hidden_file,
    option_count,
};

fn file(path: &str, detail: AppFileStatusDetail, is_included: bool) -> WorkingDirectoryFileChange {
    let initial = if is_included {
        InitialSelection::All
    } else {
        InitialSelection::None
    };
    WorkingDirectoryFileChange::new(
        path.to_owned(),
        AppFileStatus::new(detail),
        DiffSelection::from_initial_selection(initial),
    )
}

fn files() -> Vec<WorkingDirectoryFileChange> {
    vec![
        file("README.md", AppFileStatusDetail::Modified, true),
        file("docs/guide.md", AppFileStatusDetail::Deleted, true),
        file("notes/todo.txt", AppFileStatusDetail::Untracked, false),
        file("src/main.rs", AppFileStatusDetail::Modified, false),
        file("src/new.rs", AppFileStatusDetail::New, true),
    ]
}

fn subsequence(query: &str, text: &str) -> Option<PathMatch> {
    let mut wanted = query
        .chars()
        .map(|character| character.to_ascii_lowercase());
    let mut next = wanted.next();
    let mut ranges: Vec<Range<usize>> = Vec::new();
    let mut score = 0;
    for (offset, character) in text.char_indices() {
        if next == Some(character.to_ascii_lowercase()) {
            score += if offset == 0 { 10 } else { 1 };
            ranges.push(offset..offset + character.len_utf8());
            next = wanted.next();
        }
    }
    next.is_none().then_some(PathMatch { score, ranges })
}

fn filtered(filter: &FileListFilter) -> FilteredFiles {
    filter_files(
        &files(),
        filter,
        ChangesFilterVisibility::Shown,
        subsequence,
    )
}

fn indices(filtered: &FilteredFiles) -> Vec<usize> {
    filtered.file_indices().collect()
}

fn with_text(text: &str) -> FileListFilter {
    let mut filter = FileListFilter::default();
    filter.set_text(text);
    filter
}

fn with_options(options: &[FileFilterOption]) -> FileListFilter {
    let mut filter = FileListFilter::default();
    for option in options {
        filter.toggle(*option);
    }
    filter
}

#[test]
fn keeps_every_file_in_order_without_a_filter() {
    let result = filtered(&FileListFilter::default());
    assert_eq!(indices(&result), vec![0, 1, 2, 3, 4]);
    assert!(result.is_complete());
    let none: [Range<usize>; 0] = [];
    assert_eq!(result.matches(0), none);
}

#[test]
fn matches_the_text_against_paths_and_orders_by_score() {
    let result = filtered(&with_text("rs"));
    assert_eq!(indices(&result), vec![3, 4]);
    let result = filtered(&with_text("s"));
    assert_eq!(indices(&result), vec![3, 4, 1, 2]);
    assert_eq!(result.matches(0), [Range { start: 0, end: 1 }]);
    assert_eq!(result.total(), 5);
    assert!(!result.is_complete());
}

#[test]
fn combines_every_active_option() {
    let modified = with_options(&[FileFilterOption::ModifiedFiles]);
    assert_eq!(indices(&filtered(&modified)), vec![0, 3]);
    let included_modified = with_options(&[
        FileFilterOption::ModifiedFiles,
        FileFilterOption::IncludedInCommit,
    ]);
    assert_eq!(indices(&filtered(&included_modified)), vec![0]);
    let new_files = with_options(&[FileFilterOption::NewFiles]);
    assert_eq!(indices(&filtered(&new_files)), vec![2, 4]);
    let excluded = with_options(&[FileFilterOption::ExcludedFromCommit]);
    assert_eq!(indices(&filtered(&excluded)), vec![2, 3]);
    let deleted = with_options(&[FileFilterOption::DeletedFiles]);
    assert_eq!(indices(&filtered(&deleted)), vec![1]);
}

#[test]
fn ignores_the_filter_while_it_is_hidden() {
    let filter = with_text("zzz");
    let result = filter_files(
        &files(),
        &filter,
        ChangesFilterVisibility::Hidden,
        subsequence,
    );
    assert_eq!(indices(&result), vec![0, 1, 2, 3, 4]);
}

#[test]
fn maps_rows_to_files_and_back() {
    let result = filtered(&with_text("s"));
    assert_eq!(result.file_index(1), Some(4));
    assert_eq!(result.row_of(2), Some(3));
    assert_eq!(result.row_of(0), None);
    assert_eq!(result.file_index(9), None);
}

#[test]
fn toggles_options_and_clears_everything() {
    let mut filter = with_options(&[FileFilterOption::NewFiles]);
    assert!(filter.is_enabled(FileFilterOption::NewFiles));
    filter.toggle(FileFilterOption::NewFiles);
    assert!(!filter.has_active_filters());
    assert!(filter.set_text("main"));
    assert!(!filter.set_text("main"));
    filter.toggle(FileFilterOption::DeletedFiles);
    assert_eq!(filter.active_option_count(), 1);
    filter.show_only_included_files();
    assert_eq!(filter.text(), "");
    assert!(filter.is_enabled(FileFilterOption::IncludedInCommit));
    assert_eq!(filter.active_option_count(), 1);
    filter.clear();
    assert!(!filter.has_active_filters());
}

#[test]
fn describes_the_filters_that_found_nothing() {
    assert_eq!(FileListFilter::default().no_results_message(), None);
    let prefix = "Sorry, I can't find any changed files matching the following filters: ";
    let message = |filter: &FileListFilter| filter.no_results_message().unwrap();
    assert_eq!(message(&with_text("zzz")), format!("{prefix}\"zzz\""));
    let mut two = with_text("zzz");
    two.toggle(FileFilterOption::NewFiles);
    assert_eq!(message(&two), format!("{prefix}\"zzz\" and New files"));
    two.toggle(FileFilterOption::IncludedInCommit);
    assert_eq!(
        message(&two),
        format!("{prefix}\"zzz\", Included in commit, and New files")
    );
}

#[test]
fn counts_each_option_among_the_visible_files() {
    let all = filtered(&FileListFilter::default());
    let count = |option| option_count(&files(), &all, option);
    assert_eq!(count(FileFilterOption::IncludedInCommit), 3);
    assert_eq!(count(FileFilterOption::ExcludedFromCommit), 2);
    assert_eq!(count(FileFilterOption::NewFiles), 2);
    assert_eq!(count(FileFilterOption::ModifiedFiles), 2);
    assert_eq!(count(FileFilterOption::DeletedFiles), 1);
    let narrowed = filtered(&with_text("src"));
    assert_eq!(
        option_count(&files(), &narrowed, FileFilterOption::NewFiles),
        1
    );
}

#[test]
fn computes_the_include_state_of_the_visible_files() {
    let state = |filter: &FileListFilter| filtered_include_state(&files(), &filtered(filter));
    assert_eq!(
        state(&with_options(&[FileFilterOption::IncludedInCommit])),
        IncludeAllState::All
    );
    assert_eq!(
        state(&with_options(&[FileFilterOption::ExcludedFromCommit])),
        IncludeAllState::None
    );
    assert_eq!(state(&FileListFilter::default()), IncludeAllState::Partial);
    assert_eq!(state(&with_text("zzz")), IncludeAllState::None);
    let selectable = BTreeSet::from([1, 2]);
    let partial = DiffSelection::from_initial_selection(InitialSelection::All)
        .with_selectable_lines(selectable)
        .with_line_selection(1, false);
    let mixed = vec![files()[0].with_selection(partial)];
    let all = FilteredFiles::all(1);
    assert_eq!(
        filtered_include_state(&mixed, &all),
        IncludeAllState::Partial
    );
}

#[test]
fn detects_committed_files_hidden_by_the_filter() {
    let hides =
        |filter: &FileListFilter| is_committing_hidden_file(&files(), &filtered(filter), filter);
    assert!(!hides(&FileListFilter::default()));
    assert!(hides(&with_text("src")));
    assert!(!hides(&with_options(&[FileFilterOption::IncludedInCommit])));
    assert!(hides(&with_options(&[
        FileFilterOption::ExcludedFromCommit
    ])));
    assert!(hides(&with_text("s")));
    assert_eq!(committed_file_count(&files()), 3);
}
