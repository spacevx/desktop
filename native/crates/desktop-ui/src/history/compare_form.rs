use desktop_kit::{
    icons::{icon, octicons},
    tokens::{Tokens, history as layout},
};
use desktop_models::{Branch, BranchKind};
use gpui_kit::{
    InteractiveElement, IntoElement, ParentElement, Role, SharedString, StatefulInteractiveElement,
    Styled, base::A11yDisabledExt, div,
};

const FILTER_LABEL: &str = "Branch filter";
const SELECT_PLACEHOLDER: &str = "Select branch to compare…";
const NO_BRANCHES_PLACEHOLDER: &str = "No branches to compare";

pub(super) fn placeholder(branches: &[Branch], current: Option<&Branch>) -> SharedString {
    let has_other_branch = branches.iter().any(|branch| {
        current
            .is_none_or(|current| current.name != branch.name || current.kind != BranchKind::Local)
    });
    if has_other_branch {
        SELECT_PLACEHOLDER.into()
    } else {
        NO_BRANCHES_PLACEHOLDER.into()
    }
}

pub(super) fn compare_form(placeholder: SharedString, tokens: &Tokens) -> impl IntoElement {
    let field = div()
        .id("compare-branch-filter")
        .role(Role::TextInput)
        .aria_label(FILTER_LABEL)
        .flex()
        .flex_row()
        .items_center()
        .h(tokens.text_field_height)
        .border(tokens.base_border.width)
        .border_color(tokens.base_border.color)
        .rounded(tokens.border_radius)
        .bg(tokens.box_alt_background_color)
        .child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .pl(layout::FANCY_ICON_LEFT_PADDING)
                .opacity(layout::FANCY_ICON_OPACITY)
                .child(
                    icon(octicons::GIT_BRANCH, layout::FANCY_ICON_HEIGHT)
                        .text_color(tokens.text_color),
                ),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .px(tokens.spacing_half)
                .truncate()
                .text_color(tokens.box_placeholder_color)
                .child(placeholder),
        )
        .a11y_disabled(true);
    div()
        .flex_none()
        .p(tokens.spacing_half)
        .bg(tokens.box_alt_background_color)
        .border_b(tokens.base_border.width)
        .border_color(tokens.base_border.color)
        .child(field)
}

#[cfg(test)]
mod tests {
    use desktop_models::{Branch, BranchKind, BranchName, CommitSha};

    use super::placeholder;

    fn branch(name: &str, kind: BranchKind) -> Branch {
        Branch {
            name: BranchName::new(name).unwrap(),
            upstream: None,
            tip: CommitSha::new("0123456789abcdef0123456789abcdef01234567").unwrap(),
            kind,
            reference: format!("refs/heads/{name}"),
        }
    }

    #[test]
    fn invites_a_comparison_only_when_another_branch_exists() {
        let main = branch("main", BranchKind::Local);
        let alone = [main.clone()];
        assert_eq!(
            placeholder(&alone, Some(&main)).as_ref(),
            "No branches to compare"
        );
        let several = [main.clone(), branch("origin/main", BranchKind::Remote)];
        assert_eq!(
            placeholder(&several, Some(&main)).as_ref(),
            "Select branch to compare…"
        );
    }
}
