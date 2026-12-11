use std::rc::Rc;

use desktop_kit::{
    Availability, Checkbox, CheckboxValue, ListHandle, RowContext, Theme, TooltipDirection,
    TooltipExt,
    icons::icon,
    tokens::{Tokens, changes as layout},
};
use desktop_models::{DiffSelectionType, WorkingDirectoryFileChange};
use desktop_state::{FilteredFiles, RepositoryState, SelectionGesture, normalize_path};
use gpui_kit::{
    AnyElement, App, Entity, InteractiveElement, IntoElement, MouseButton, MouseDownEvent,
    ParentElement, Pixels, Rgba, SharedString, Stateful, Styled, Window, div,
    prelude::FluentBuilder,
};

use super::{context_menu, path_label::PathLabel, selection, status_badge::StatusBadge};
use crate::integrations::editor_on_double_click;

const ROW_ID: &str = "changed-file";
const CHECKBOX_ID: &str = "include-file";
const STATUS_ID: &str = "file-status";
const HORIZONTAL_PADDING_COUNT: f32 = 2.0;

#[derive(Clone)]
pub(super) struct RowSource {
    pub(super) repository: Entity<RepositoryState>,
    pub(super) list: ListHandle,
    pub(super) list_width: Pixels,
    pub(super) rows: Rc<FilteredFiles>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Emphasis {
    Resting,
    Selected,
    SelectedActive,
}

impl Emphasis {
    const fn of(file: &RowFile, context: RowContext) -> Self {
        match (
            context.is_selected || file.is_selected,
            context.is_list_focused,
        ) {
            (false, _) => Self::Resting,
            (true, false) => Self::Selected,
            (true, true) => Self::SelectedActive,
        }
    }

    const fn directory_color(self, tokens: &Tokens) -> Rgba {
        match self {
            Self::Resting => tokens.text_secondary_color,
            Self::Selected => tokens.box_selected_text_color,
            Self::SelectedActive => tokens.box_selected_active_text_color,
        }
    }

    const fn text_color(self, tokens: &Tokens) -> Rgba {
        match self {
            Self::Resting => tokens.text_color,
            Self::Selected => tokens.box_selected_text_color,
            Self::SelectedActive => tokens.box_selected_active_text_color,
        }
    }

    const fn status_color(self, badge: StatusBadge, tokens: &Tokens) -> Rgba {
        match self {
            Self::Resting | Self::Selected => badge.color(tokens),
            Self::SelectedActive => tokens.box_selected_active_text_color,
        }
    }

    fn painted(self, row: Stateful<gpui_kit::Div>, tokens: &Tokens) -> Stateful<gpui_kit::Div> {
        match self {
            Self::Resting => row,
            Self::Selected => row
                .bg(tokens.box_selected_background_color)
                .text_color(tokens.box_selected_text_color),
            Self::SelectedActive => row
                .bg(tokens.box_selected_active_background_color)
                .text_color(tokens.box_selected_active_text_color),
        }
    }
}

struct RowFile {
    path: String,
    old_path: Option<String>,
    badge: StatusBadge,
    value: CheckboxValue,
    is_selected: bool,
    can_toggle: bool,
}

impl RowFile {
    fn read(repository: &RepositoryState, index: usize) -> Option<Self> {
        let changes = repository.changes();
        let file = changes.working_directory().files().get(index)?;
        Some(Self {
            path: file.path.clone(),
            old_path: file.status.old_path().map(str::to_owned),
            badge: StatusBadge::of(&file.status),
            value: checkbox_value(file),
            is_selected: changes.is_selected(&file.id()),
            can_toggle: !repository.is_committing(),
        })
    }
}

fn checkbox_value(file: &WorkingDirectoryFileChange) -> CheckboxValue {
    match file.selection.selection_type() {
        DiffSelectionType::All => CheckboxValue::On,
        DiffSelectionType::Partial => CheckboxValue::Mixed,
        DiffSelectionType::None => CheckboxValue::Off,
    }
}

const fn inclusion_label(value: CheckboxValue) -> &'static str {
    match value {
        CheckboxValue::On => "included",
        CheckboxValue::Mixed => "partially included",
        CheckboxValue::Off => "not included",
    }
}

pub(super) fn row_label(repository: &RepositoryState, index: usize) -> SharedString {
    let files = repository.changes().working_directory().files();
    let Some(file) = files.get(index) else {
        return SharedString::default();
    };
    SharedString::from(format!(
        "{} {} {}",
        normalize_path(&file.path),
        StatusBadge::of(&file.status).label(),
        inclusion_label(checkbox_value(file)),
    ))
}

fn path_width(list_width: Pixels, tokens: &Tokens) -> Pixels {
    list_width
        - tokens.spacing * HORIZONTAL_PADDING_COUNT
        - layout::CHECKBOX_COLUMN_WIDTH
        - tokens.spacing_half
        - layout::STATUS_ICON_WIDTH
}

fn checkbox(source: &RowSource, index: usize, file: &RowFile) -> impl IntoElement + use<> {
    let repository = source.repository.clone();
    let availability = if file.can_toggle {
        Availability::Enabled
    } else {
        Availability::Disabled
    };
    div()
        .flex()
        .flex_none()
        .w(layout::CHECKBOX_COLUMN_WIDTH)
        .child(
            Checkbox::new(
                (CHECKBOX_ID, index),
                format!("Include {}", normalize_path(&file.path)),
            )
            .without_visible_label()
            .value(file.value)
            .availability(availability)
            .on_change(move |_value, _window, cx| selection::toggle_file(&repository, index, cx)),
        )
}

fn status(index: usize, badge: StatusBadge, color: Rgba) -> impl IntoElement {
    div()
        .id((STATUS_ID, index))
        .flex()
        .flex_none()
        .child(icon(badge.icon(), layout::STATUS_ICON_HEIGHT).text_color(color))
        .with_tooltip(badge.label(), TooltipDirection::South)
}

fn modified_click(
    source: &RowSource,
    row: usize,
) -> impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static {
    let source = source.clone();
    move |event, window, cx| {
        let gesture = if event.modifiers.shift {
            SelectionGesture::Extend
        } else if event.modifiers.control {
            SelectionGesture::Toggle
        } else {
            return;
        };
        source.list.focus(window, cx);
        selection::click_visible_row(&source.repository, &source.rows, row, gesture, cx);
        cx.stop_propagation();
    }
}

fn menu_click(
    source: &RowSource,
    index: usize,
) -> impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static {
    let source = source.clone();
    move |_event, window, cx| {
        source.list.focus(window, cx);
        context_menu::open_for_file(&source.repository, index, window, cx);
    }
}

pub(super) fn file_row(
    source: &RowSource,
    context: RowContext,
    window: &Window,
    cx: &App,
) -> AnyElement {
    let tokens = Theme::tokens(cx);
    let visible_row = context.index;
    let Some(index) = source.rows.file_index(visible_row) else {
        return div().into_any_element();
    };
    let Some(file) = RowFile::read(source.repository.read(cx), index) else {
        return div().into_any_element();
    };
    let emphasis = Emphasis::of(&file, context);
    let label = PathLabel {
        path: &file.path,
        old_path: file.old_path.as_deref(),
        available_width: path_width(source.list_width, tokens),
        directory_color: emphasis.directory_color(tokens),
        text_color: emphasis.text_color(tokens),
        matches: source.rows.matches(visible_row),
    };
    let row = div()
        .id((ROW_ID, index))
        .flex()
        .flex_row()
        .items_center()
        .size_full()
        .min_w_0()
        .px(tokens.spacing)
        .border_b(tokens.base_border.width)
        .border_color(tokens.base_border.color);
    row.when(!context.is_selected, |row| emphasis.painted(row, tokens))
        .on_mouse_down(MouseButton::Left, modified_click(source, visible_row))
        .on_mouse_down(
            MouseButton::Left,
            editor_on_double_click(source.repository.clone(), file.path.clone()),
        )
        .on_mouse_down(MouseButton::Right, menu_click(source, index))
        .child(checkbox(source, index, &file))
        .child(label.render(tokens, window))
        .child(status(
            index,
            file.badge,
            emphasis.status_color(file.badge, tokens),
        ))
        .into_any_element()
}
