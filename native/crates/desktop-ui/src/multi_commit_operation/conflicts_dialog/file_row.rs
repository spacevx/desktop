use std::path::PathBuf;

use desktop_kit::{
    Availability, Button, ButtonSize, Theme, TooltipDirection, TooltipExt,
    icons::{icon, octicons},
    tokens::{Tokens, merge as metrics},
};
use desktop_models::{ConflictedFileStatus, ManualConflictResolution};
use desktop_state::{
    RepositoryState, conflict_count_label, has_unresolved_conflicts, manual_conflict_message,
    manual_resolution_label, resolved_file_summary,
};
use desktop_win::context_menu::{self, Availability as MenuAvailability, Entry, MenuOwner};
use gpui_kit::{
    AnyElement, App, Div, ElementId, Entity, InteractiveElement, IntoElement, ParentElement,
    RenderOnce, Stateful, Styled, Window, div,
};

use crate::integrations::open_in_external_editor;

const DEFAULT_EDITOR: &str = "editor";
const NO_EDITOR: &str = "No editor configured in Options > Advanced";
const OPTIONS_LABEL: &str = "File resolution options";
const RESOLVE_LABEL: &str = "Resolve";
const UNDO_LABEL: &str = "Undo";
const OPEN_WITH_DEFAULT_PROGRAM: &str = "Open with default program";
const SHOW_IN_EXPLORER: &str = "Show in Explorer";
const GIT_SEPARATOR: char = '/';

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MenuChoice {
    OpenWithDefaultProgram,
    ShowInExplorer,
    Resolve(ManualConflictResolution),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MenuKind {
    Markers,
    Manual,
}

#[derive(Clone)]
pub(super) struct FileRowContext {
    pub(super) repository: Entity<RepositoryState>,
    pub(super) root: PathBuf,
    pub(super) our_branch: Option<String>,
    pub(super) their_branch: Option<String>,
    pub(super) editor: Option<String>,
}

#[derive(IntoElement)]
pub(super) struct FileRow {
    pub(super) index: usize,
    pub(super) path: String,
    pub(super) status: ConflictedFileStatus,
    pub(super) resolution: Option<ManualConflictResolution>,
    pub(super) context: FileRowContext,
}

impl FileRowContext {
    fn full_path(&self, path: &str) -> PathBuf {
        path.split(GIT_SEPARATOR)
            .fold(self.root.clone(), |full, component| full.join(component))
    }

    fn resolve(&self, path: &str, resolution: Option<ManualConflictResolution>, cx: &mut App) {
        self.repository.update(cx, |repository, cx| {
            repository.set_manual_resolution(path, resolution, cx);
        });
    }
}

fn menu_choices(row: &FileRow, kind: MenuKind) -> Vec<(Entry, Option<MenuChoice>)> {
    let entry = row.status.entry();
    let item = |label: String| Entry::Item {
        label,
        availability: MenuAvailability::Enabled,
    };
    let mut choices = Vec::new();
    if kind == MenuKind::Markers {
        choices.push((
            item(OPEN_WITH_DEFAULT_PROGRAM.to_owned()),
            Some(MenuChoice::OpenWithDefaultProgram),
        ));
        choices.push((
            item(SHOW_IN_EXPLORER.to_owned()),
            Some(MenuChoice::ShowInExplorer),
        ));
        choices.push((Entry::Separator, None));
    }
    choices.push((
        item(manual_resolution_label(
            entry.us,
            row.context.our_branch.as_deref(),
        )),
        Some(MenuChoice::Resolve(ManualConflictResolution::Ours)),
    ));
    choices.push((
        item(manual_resolution_label(
            entry.them,
            row.context.their_branch.as_deref(),
        )),
        Some(MenuChoice::Resolve(ManualConflictResolution::Theirs)),
    ));
    choices
}

fn open_menu(
    choices: Vec<(Entry, Option<MenuChoice>)>,
    path: String,
    context: FileRowContext,
    window: &Window,
    cx: &mut App,
) {
    let owner = match MenuOwner::of(window) {
        Ok(owner) => owner,
        Err(error) => {
            log::error!("cannot open the file resolution menu: {error}");
            return;
        }
    };
    let entries: Vec<Entry> = choices.iter().map(|(entry, _)| entry.clone()).collect();
    cx.spawn(async move |cx| {
        let chosen = match context_menu::show(owner, &entries) {
            Ok(chosen) => chosen,
            Err(error) => {
                log::error!("cannot show the file resolution menu: {error}");
                return;
            }
        };
        let Some(choice) = chosen
            .and_then(|index| choices.get(index))
            .and_then(|(_, choice)| *choice)
        else {
            return;
        };
        cx.update(|cx| match choice {
            MenuChoice::OpenWithDefaultProgram => cx.open_with_system(&context.full_path(&path)),
            MenuChoice::ShowInExplorer => cx.reveal_path(&context.full_path(&path)),
            MenuChoice::Resolve(resolution) => context.resolve(&path, Some(resolution), cx),
        });
    })
    .detach();
}

fn path_column(path: &str, status: AnyElement) -> Div {
    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .items_start()
        .child(div().max_w_full().truncate().child(path.to_owned()))
        .child(status)
}

fn green_circle(tokens: &Tokens) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(metrics::GREEN_CIRCLE_SIZE)
        .rounded_full()
        .bg(tokens.color_new)
        .text_color(tokens.background_color)
        .child(
            icon(octicons::CHECK, metrics::GREEN_CIRCLE_ICON_HEIGHT)
                .text_color(tokens.background_color),
        )
}

impl FileRow {
    fn id(&self, name: &'static str) -> ElementId {
        ElementId::from((name, self.index))
    }

    fn editor_button(&self) -> Stateful<Div> {
        let editor = self.context.editor.as_deref();
        let label = format!("Open in {}", editor.unwrap_or(DEFAULT_EDITOR));
        let path = self.context.full_path(&self.path);
        let button = Button::new(self.id("open-in-editor-button"), label)
            .size(ButtonSize::Small)
            .availability(if editor.is_some() {
                Availability::Enabled
            } else {
                Availability::Disabled
            })
            .on_click(move |_event, _window, cx| open_in_external_editor(&path, cx));
        let container = div().id(self.id("open-in-editor")).child(button);
        if editor.is_some() {
            container
        } else {
            container.with_tooltip(NO_EDITOR, TooltipDirection::North)
        }
    }

    fn menu_button(&self, kind: MenuKind, tokens: &Tokens) -> Button {
        let arrow = icon(octicons::TRIANGLE_DOWN, metrics::ARROW_MENU_ICON_HEIGHT)
            .text_color(tokens.secondary_button_text_color);
        let choices = menu_choices(self, kind);
        let path = self.path.clone();
        let context = self.context.clone();
        let button = match kind {
            MenuKind::Markers => Button::new(self.id("resolution-options"), OPTIONS_LABEL)
                .without_visible_label()
                .child(arrow),
            MenuKind::Manual => Button::new(self.id("resolve"), RESOLVE_LABEL).child(arrow),
        };
        button
            .size(ButtonSize::Small)
            .on_click(move |_event, window, cx| {
                open_menu(choices.clone(), path.clone(), context.clone(), window, cx);
            })
    }

    fn conflicted_with_markers(&self, count: usize, tokens: &Tokens) -> Vec<AnyElement> {
        let status = div()
            .text_color(tokens.color_conflicted)
            .child(conflict_count_label(count))
            .into_any_element();
        let editor = self.editor_button();
        vec![
            path_column(&self.path, status).into_any_element(),
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap(tokens.spacing_half)
                .child(editor)
                .child(self.menu_button(MenuKind::Markers, tokens))
                .into_any_element(),
        ]
    }

    fn manual(&self, tokens: &Tokens) -> Vec<AnyElement> {
        let message = manual_conflict_message(
            &self.status,
            self.context.our_branch.as_deref(),
            self.context.their_branch.as_deref(),
        );
        let status = div()
            .text_color(tokens.color_conflicted)
            .child(message)
            .into_any_element();
        vec![
            path_column(&self.path, status).into_any_element(),
            div()
                .flex()
                .flex_none()
                .items_center()
                .child(self.menu_button(MenuKind::Manual, tokens))
                .into_any_element(),
        ]
    }

    fn resolved(&self, tokens: &Tokens) -> Vec<AnyElement> {
        let branch = match self.resolution {
            Some(ManualConflictResolution::Ours) => self.context.our_branch.as_deref(),
            Some(ManualConflictResolution::Theirs) => self.context.their_branch.as_deref(),
            None => None,
        };
        let summary = resolved_file_summary(&self.status, self.resolution, branch);
        let status = div()
            .text_color(tokens.color_new)
            .child(summary.text().to_owned())
            .into_any_element();
        let path = self.path.clone();
        let context = self.context.clone();
        let undo = self.resolution.map(|_| {
            div().flex_none().mr(tokens.spacing_half).child(
                Button::new(self.id("undo"), UNDO_LABEL)
                    .size(ButtonSize::Small)
                    .on_click(move |_event, _window, cx| context.resolve(&path, None, cx)),
            )
        });
        let mut children = vec![path_column(&self.path, status).into_any_element()];
        children.extend(undo.map(IntoElement::into_any_element));
        children.push(green_circle(tokens).into_any_element());
        children
    }
}

impl RenderOnce for FileRow {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = Theme::tokens(cx);
        let is_unresolved = has_unresolved_conflicts(&self.status, self.resolution);
        let children = match (&self.status, is_unresolved) {
            (
                ConflictedFileStatus::WithMarkers {
                    conflict_marker_count,
                    ..
                },
                true,
            ) => self.conflicted_with_markers(*conflict_marker_count, tokens),
            (ConflictedFileStatus::Manual { .. }, true) => self.manual(tokens),
            (
                ConflictedFileStatus::WithMarkers { .. } | ConflictedFileStatus::Manual { .. },
                false,
            ) => self.resolved(tokens),
        };
        div()
            .flex()
            .flex_row()
            .items_start()
            .w_full()
            .mb(tokens.spacing_double)
            .child(
                icon(octicons::FILE_CODE, metrics::FILE_ICON_HEIGHT)
                    .text_color(tokens.text_color)
                    .flex_none()
                    .mr(tokens.spacing),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .gap(tokens.spacing)
                    .children(children),
            )
    }
}
