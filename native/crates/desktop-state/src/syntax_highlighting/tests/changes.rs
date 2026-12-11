use std::sync::Arc;

use desktop_models::{
    AppFileStatus, AppFileStatusDetail, Diff, DiffLine, DiffLineType, DiffSelection,
    InitialSelection, WorkingDirectoryFileChange, WorkingDirectoryStatus,
};

use super::text_diff;
use crate::{ChangesState, DiffSyntax, PartialSelections, SyntaxSpan, TokenClass, VersionSyntax};

fn file(path: &str) -> WorkingDirectoryFileChange {
    WorkingDirectoryFileChange::new(
        path.to_owned(),
        AppFileStatus::new(AppFileStatusDetail::Modified),
        DiffSelection::from_initial_selection(InitialSelection::All),
    )
}

fn diff(text: &str) -> Diff {
    Diff::Text(text_diff(vec![
        DiffLine::new(
            "@@ -1 +1 @@".to_owned(),
            DiffLineType::Hunk,
            None,
            None,
            None,
        ),
        DiffLine::new(
            format!("+{text}"),
            DiffLineType::Add,
            Some(1),
            None,
            Some(1),
        ),
    ]))
}

fn syntax() -> DiffSyntax {
    let spans = vec![SyntaxSpan {
        range: 0..3,
        class: TokenClass::Keyword,
    }];
    DiffSyntax::new(
        VersionSyntax::default(),
        [(1, spans.into_boxed_slice())].into(),
    )
}

fn showing(text: &str) -> (ChangesState, String, Arc<Diff>) {
    let mut state = ChangesState::default();
    let files = vec![file("a.rs"), file("b.rs")];
    state.update_from_status(
        &WorkingDirectoryStatus::from_files(files),
        PartialSelections::Keep,
    );
    let id = file("a.rs").id();
    assert!(state.apply_diff(&id, diff(text)));
    let shown = Arc::clone(state.diff().unwrap());
    (state, id, shown)
}

#[test]
fn stores_the_syntax_of_the_diff_it_was_computed_for() {
    let (mut state, id, shown) = showing("let a = 1;");
    assert!(state.apply_syntax(&id, &shown, syntax()));
    assert_eq!(state.syntax().map(AsRef::as_ref), Some(&syntax()));
}

#[test]
fn rejects_a_syntax_computed_for_another_file_or_diff() {
    let (mut state, id, shown) = showing("let a = 1;");
    assert!(!state.apply_syntax(&file("b.rs").id(), &shown, syntax()));
    let equal_but_other = Arc::new(diff("let a = 1;"));
    assert!(!state.apply_syntax(&id, &equal_but_other, syntax()));
    assert!(state.syntax().is_none());
    state.select_files(vec![file("b.rs").id()]);
    assert!(!state.apply_syntax(&id, &shown, syntax()));
    assert!(state.syntax().is_none());
}

#[test]
fn keeps_the_syntax_while_the_diff_is_unchanged() {
    let (mut state, id, shown) = showing("let a = 1;");
    assert!(state.apply_syntax(&id, &shown, syntax()));
    assert!(state.apply_diff(&id, diff("let a = 1;")));
    assert!(state.syntax().is_some());
    assert!(state.apply_diff(&id, diff("let a = 2;")));
    assert!(state.syntax().is_none());
}

#[test]
fn forgets_the_syntax_when_the_selection_changes() {
    let (mut state, id, shown) = showing("let a = 1;");
    assert!(state.apply_syntax(&id, &shown, syntax()));
    state.select_files(vec![file("b.rs").id()]);
    assert!(state.syntax().is_none());
}
