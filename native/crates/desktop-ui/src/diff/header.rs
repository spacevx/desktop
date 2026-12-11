use desktop_kit::{
    Theme, TooltipDirection, TooltipExt,
    icons::{IconSymbol, icon, octicons},
    tokens::{Tokens, diff as metrics},
};
use desktop_models::{
    AppFileStatus, AppFileStatusDetail, ConflictedFileStatus, WorkingDirectoryFileChange,
};
use desktop_state::{DisplayPath, status_label};
use gpui_kit::{
    AnyElement, App, Div, InteractiveElement, IntoElement, ParentElement, RenderOnce, Rgba, Role,
    SharedString, StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder,
};

const SEPARATOR: &str = "\\";
const RENAME_ARROW: &str = "→";

#[derive(Clone, Debug, PartialEq, Eq)]
struct PathText {
    directory: Option<SharedString>,
    file_name: SharedString,
}

impl PathText {
    fn new(path: &DisplayPath) -> Self {
        Self {
            directory: path.directory.clone().map(SharedString::from),
            file_name: path.file_name.clone().into(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StatusTone {
    New,
    Modified,
    Deleted,
    Renamed,
    Conflicted,
}

impl StatusTone {
    const fn color(self, tokens: &Tokens) -> Rgba {
        match self {
            Self::New => tokens.color_new,
            Self::Modified => tokens.color_modified,
            Self::Deleted => tokens.color_deleted,
            Self::Renamed => tokens.color_renamed,
            Self::Conflicted => tokens.color_conflicted,
        }
    }
}

const fn status_icon(status: &AppFileStatus) -> (IconSymbol, StatusTone) {
    match &status.detail {
        AppFileStatusDetail::New
        | AppFileStatusDetail::Untracked
        | AppFileStatusDetail::Copied { .. } => (octicons::DIFF_ADDED, StatusTone::New),
        AppFileStatusDetail::Modified => (octicons::DIFF_MODIFIED, StatusTone::Modified),
        AppFileStatusDetail::Deleted => (octicons::DIFF_REMOVED, StatusTone::Deleted),
        AppFileStatusDetail::Renamed { .. } => (octicons::DIFF_RENAMED, StatusTone::Renamed),
        AppFileStatusDetail::Conflicted(ConflictedFileStatus::WithMarkers {
            conflict_marker_count: 0,
            ..
        }) => (octicons::CHECK, StatusTone::New),
        AppFileStatusDetail::Conflicted(
            ConflictedFileStatus::WithMarkers { .. } | ConflictedFileStatus::Manual { .. },
        ) => (octicons::ALERT, StatusTone::Conflicted),
    }
}

#[derive(Clone, Debug)]
pub(crate) struct HeaderModel {
    file_id: String,
    path: PathText,
    old_path: Option<PathText>,
    icon: IconSymbol,
    tone: StatusTone,
    status: &'static str,
    accessible_name: SharedString,
    diff_label: SharedString,
}

impl HeaderModel {
    pub(super) fn of(file: &WorkingDirectoryFileChange) -> Self {
        Self::of_parts(file.id(), &file.path, &file.status)
    }

    pub(crate) fn of_parts(file_id: String, path: &str, file_status: &AppFileStatus) -> Self {
        let path = DisplayPath::new(path);
        let old_path = file_status.old_path().map(DisplayPath::new);
        let status = status_label(file_status);
        let (icon, tone) = status_icon(file_status);
        let accessible_name = match &old_path {
            Some(old_path) => format!(
                "{} {RENAME_ARROW} {}, {status}",
                old_path.full(),
                path.full()
            ),
            None => format!("{}, {status}", path.full()),
        };
        Self {
            file_id,
            path: PathText::new(&path),
            old_path: old_path.as_ref().map(PathText::new),
            icon,
            tone,
            status,
            accessible_name: accessible_name.into(),
            diff_label: format!("Diff of {}", path.full()).into(),
        }
    }

    pub(crate) fn diff_label(&self) -> SharedString {
        self.diff_label.clone()
    }

    pub(super) fn is_for(&self, file: &WorkingDirectoryFileChange) -> bool {
        self.file_id == file.id()
    }
}

fn path_text(path: PathText, tokens: &Tokens) -> Div {
    let PathText {
        directory,
        file_name,
    } = path;
    div()
        .flex()
        .flex_row()
        .min_w_0()
        .overflow_hidden()
        .when_some(directory, |text, directory| {
            text.child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_color(tokens.text_secondary_color)
                    .child(directory),
            )
            .child(
                div()
                    .flex_none()
                    .text_color(tokens.text_secondary_color)
                    .child(SEPARATOR),
            )
        })
        .child(div().flex_none().max_w_full().truncate().child(file_name))
}

#[derive(IntoElement)]
pub(crate) struct DiffHeader {
    model: HeaderModel,
    options: Option<AnyElement>,
}

impl DiffHeader {
    pub(crate) const fn new(model: HeaderModel) -> Self {
        Self {
            model,
            options: None,
        }
    }

    pub(super) fn options(mut self, options: AnyElement) -> Self {
        self.options = Some(options);
        self
    }
}

impl RenderOnce for DiffHeader {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = Theme::tokens(cx);
        let model = self.model;
        let label = div()
            .flex()
            .flex_row()
            .flex_1()
            .items_center()
            .min_w_0()
            .mr(tokens.spacing_half)
            .when_some(model.old_path, |label, old_path| {
                label.child(path_text(old_path, tokens)).child(
                    icon(octicons::ARROW_RIGHT, metrics::STATUS_ICON_HEIGHT)
                        .mx(tokens.spacing_half)
                        .text_color(tokens.text_color),
                )
            })
            .child(path_text(model.path, tokens));
        let status = div()
            .id("diff-header-status")
            .role(Role::Image)
            .aria_label(model.status)
            .flex_none()
            .child(
                icon(model.icon, metrics::STATUS_ICON_HEIGHT).text_color(model.tone.color(tokens)),
            )
            .with_tooltip(model.status, TooltipDirection::North);
        div()
            .id("diff-header")
            .role(Role::Header)
            .aria_label(model.accessible_name)
            .flex()
            .flex_row()
            .flex_none()
            .items_center()
            .px(tokens.spacing)
            .py(tokens.spacing_half)
            .bg(tokens.box_alt_background_color)
            .border_b_1()
            .border_color(tokens.diff_border_color)
            .child(label)
            .children(self.options)
            .child(status)
    }
}

#[cfg(test)]
mod tests {
    use desktop_models::{
        AppFileStatus, AppFileStatusDetail, DiffSelection, InitialSelection,
        WorkingDirectoryFileChange,
    };

    use super::HeaderModel;

    fn file(path: &str, detail: AppFileStatusDetail) -> WorkingDirectoryFileChange {
        WorkingDirectoryFileChange::new(
            path.to_owned(),
            AppFileStatus::new(detail),
            DiffSelection::from_initial_selection(InitialSelection::All),
        )
    }

    #[test]
    fn names_a_changed_file_with_its_status() {
        let model = HeaderModel::of(&file("src/main.rs", AppFileStatusDetail::Modified));
        assert_eq!(model.accessible_name.as_ref(), r"src\main.rs, Modified");
        assert_eq!(model.status, "Modified");
        assert_eq!(model.diff_label().as_ref(), r"Diff of src\main.rs");
        assert!(model.old_path.is_none());
    }

    #[test]
    fn names_both_paths_of_a_renamed_file() {
        let renamed = file(
            "docs/new.md",
            AppFileStatusDetail::Renamed {
                old_path: "old.md".to_owned(),
                includes_modifications: false,
            },
        );
        let model = HeaderModel::of(&renamed);
        assert_eq!(
            model.accessible_name.as_ref(),
            r"old.md → docs\new.md, Renamed"
        );
        assert!(model.is_for(&renamed));
        assert!(!model.is_for(&file("docs/new.md", AppFileStatusDetail::Modified)));
    }
}
