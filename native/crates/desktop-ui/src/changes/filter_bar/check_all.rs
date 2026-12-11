use desktop_kit::{Availability, Checkbox, CheckboxValue, tokens::changes as layout};
use desktop_models::IncludeAllState;
use desktop_state::{
    FilteredFiles, RepositoryState, filtered_changed_files_label, filtered_include_state,
};
use gpui_kit::{
    App, Context, Entity, InteractiveElement, IntoElement, MouseButton, ParentElement, Styled, div,
};

use super::ChangesFilterView;
use crate::changes::context_menu;

const fn checkbox_value(state: IncludeAllState) -> CheckboxValue {
    match state {
        IncludeAllState::All => CheckboxValue::On,
        IncludeAllState::Partial => CheckboxValue::Mixed,
        IncludeAllState::None => CheckboxValue::Off,
    }
}

fn include_visible_files(repository: &Entity<RepositoryState>, rows: &FilteredFiles, cx: &mut App) {
    repository.update(cx, |repository, cx| {
        let files = repository.changes().working_directory().files();
        let is_included = match filtered_include_state(files, rows) {
            IncludeAllState::All => false,
            IncludeAllState::Partial | IncludeAllState::None => true,
        };
        let ids: Vec<String> = rows
            .files(files)
            .map(desktop_models::WorkingDirectoryFileChange::id)
            .collect();
        repository.set_files_included(&ids, is_included, cx);
    });
}

impl ChangesFilterView {
    pub(super) fn check_all(&self, cx: &Context<'_, Self>) -> impl IntoElement + use<> {
        let state = self.repository.read(cx);
        let files = state.changes().working_directory().files();
        let availability = if files.is_empty() || state.is_committing() {
            Availability::Disabled
        } else {
            Availability::Enabled
        };
        let label = filtered_changed_files_label(self.rows.len(), files.len());
        let value = checkbox_value(filtered_include_state(files, &self.rows));
        let toggled = self.repository.clone();
        let rows = self.rows();
        let menu = self.repository.clone();
        div()
            .id("changes-header")
            .flex()
            .flex_row()
            .items_center()
            .on_mouse_down(MouseButton::Right, move |_event, window, cx| {
                context_menu::open_for_header(&menu, window, cx);
            })
            .child(
                Checkbox::new("include-all-files", label)
                    .label_gap(layout::HEADER_CHECKBOX_LABEL_GAP)
                    .value(value)
                    .availability(availability)
                    .on_change(move |_value, _window, cx| {
                        include_visible_files(&toggled, &rows, cx);
                    }),
            )
    }
}
