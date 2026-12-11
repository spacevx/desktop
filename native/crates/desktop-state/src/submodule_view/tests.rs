use std::path::PathBuf;

use desktop_models::{CommitSha, SubmoduleDiff, SubmoduleStatus};

use super::{ShaRole, SubmoduleAccess, SubmoduleDiffModel, SubmoduleItemIcon, SubmoduleSpan};

const OLD: &str = "1111111111111111111111111111111111111111";
const NEW: &str = "2222222222222222222222222222222222222222";

fn diff(url: Option<&str>, old: Option<&str>, new: Option<&str>) -> SubmoduleDiff {
    SubmoduleDiff {
        full_path: PathBuf::from(r"C:\repo\vendor\library"),
        path: "vendor/library".to_owned(),
        url: url.map(str::to_owned),
        status: SubmoduleStatus {
            has_commit_changed: true,
            has_modified_changes: false,
            has_untracked_changes: false,
        },
        old_sha: old.map(|sha| CommitSha::new(sha).unwrap()),
        new_sha: new.map(|sha| CommitSha::new(sha).unwrap()),
    }
}

fn words(spans: &[SubmoduleSpan]) -> String {
    spans
        .iter()
        .map(|span| match span {
            SubmoduleSpan::Text(text) => text.clone(),
            SubmoduleSpan::Link { label, uri } => format!("[{label}]({uri})"),
            SubmoduleSpan::Sha { sha, role } => format!("<{} {role:?}>", sha.short()),
        })
        .collect()
}

#[test]
fn links_to_the_repository_of_the_submodule() {
    let model = SubmoduleDiffModel::of(
        &diff(Some("https://github.com/desktop/dugite.git"), None, None),
        SubmoduleAccess::Committable,
    );
    let [item] = model.items.as_slice() else {
        panic!("expected one item");
    };
    assert_eq!(item.icon, SubmoduleItemIcon::Info);
    assert_eq!(
        words(&item.spans),
        "This is a submodule based on the repository [desktop/dugite](https://github.com/desktop/dugite)."
    );
    assert_eq!(
        model.repository_path,
        Some(PathBuf::from(r"C:\repo\vendor\library"))
    );
}

#[test]
fn names_other_hosts_after_the_repository() {
    let model = SubmoduleDiffModel::of(
        &diff(Some("git@gitlab.com:group/project.git"), None, None),
        SubmoduleAccess::ReadOnly,
    );
    assert_eq!(
        words(&model.items[0].spans),
        "This is a submodule based on the repository [group/project (gitlab.com)](https://gitlab.com/group/project)."
    );
}

#[test]
fn describes_a_changed_commit() {
    let model = SubmoduleDiffModel::of(
        &diff(None, Some(OLD), Some(NEW)),
        SubmoduleAccess::Committable,
    );
    assert_eq!(model.repository_path, None);
    assert_eq!(model.items[0].icon, SubmoduleItemIcon::Modified);
    assert_eq!(
        words(&model.items[0].spans),
        "This submodule changed its commit from <1111111 Previous> to <2222222 New>. This change can be committed to the parent repository."
    );
    assert_eq!(ShaRole::Previous.copy_label(), "Copy the full previous SHA");
}

#[test]
fn describes_an_added_or_removed_submodule_in_history() {
    let added = SubmoduleDiffModel::of(&diff(None, None, Some(NEW)), SubmoduleAccess::ReadOnly);
    assert_eq!(added.items[0].icon, SubmoduleItemIcon::Added);
    assert_eq!(
        words(&added.items[0].spans),
        "This submodule was added pointing at commit <2222222 Only>."
    );
    let removed =
        SubmoduleDiffModel::of(&diff(None, Some(OLD), None), SubmoduleAccess::Committable);
    assert_eq!(removed.items[0].icon, SubmoduleItemIcon::Removed);
    assert_eq!(
        words(&removed.items[0].spans),
        "This submodule has been removed while it was pointing at commit <1111111 Only>. This change can be committed to the parent repository."
    );
}

#[test]
fn describes_changes_inside_the_submodule() {
    let mut changed = diff(None, None, None);
    changed.status.has_untracked_changes = true;
    changed.status.has_modified_changes = true;
    let model = SubmoduleDiffModel::of(&changed, SubmoduleAccess::Committable);
    assert_eq!(model.items[0].icon, SubmoduleItemIcon::Untracked);
    assert!(
        words(&model.items[0].spans)
            .starts_with("This submodule has modified and untracked changes.")
    );
    changed.status.has_modified_changes = false;
    let model = SubmoduleDiffModel::of(&changed, SubmoduleAccess::Committable);
    assert!(words(&model.items[0].spans).starts_with("This submodule has untracked changes."));
    changed.status.has_untracked_changes = false;
    assert_eq!(
        SubmoduleDiffModel::of(&changed, SubmoduleAccess::Committable).items,
        Vec::new()
    );
}
