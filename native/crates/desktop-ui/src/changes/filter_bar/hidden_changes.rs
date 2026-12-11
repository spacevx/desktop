use desktop_kit::{
    LinkButton, Theme,
    icons::{icon, octicons},
    tokens::changes_filter as layout,
};
use desktop_state::{committed_file_count, hidden_changes_link_label, is_committing_hidden_file};
use gpui_kit::{AnyElement, App, InteractiveElement, IntoElement, ParentElement, Styled, div};

use super::ChangesFilterView;

const WARNING: &str = "Hidden changes will be committed.";

impl ChangesFilterView {
    pub(in crate::changes) fn hidden_changes_warning(&self, cx: &App) -> Option<AnyElement> {
        let state = self.repository.read(cx);
        let files = state.changes().working_directory().files();
        if !is_committing_hidden_file(files, &self.rows, state.file_list_filter()) {
            return None;
        }
        let tokens = Theme::tokens(cx);
        let repository = self.repository.clone();
        let link = LinkButton::new(
            "hidden-changes-link",
            hidden_changes_link_label(committed_file_count(files)),
        )
        .on_click(move |_event, _window, cx| {
            repository.update(cx, |repository, cx| {
                repository.show_files_to_be_committed(cx);
            });
        });
        let element = div()
            .id("hidden-changes-warning")
            .flex()
            .flex_row()
            .flex_wrap()
            .flex_none()
            .items_center()
            .px(tokens.spacing)
            .py(tokens.spacing_half)
            .mb(-layout::HIDDEN_CHANGES_BORDER_WIDTH)
            .bg(tokens.file_warning_background_color)
            .border_t(layout::HIDDEN_CHANGES_BORDER_WIDTH)
            .border_b(layout::HIDDEN_CHANGES_BORDER_WIDTH)
            .border_color(tokens.file_warning_border_color)
            .child(
                icon(octicons::ALERT, layout::HIDDEN_CHANGES_ICON_HEIGHT)
                    .mr(tokens.spacing_half)
                    .text_color(tokens.file_warning_color),
            )
            .child(div().mr(tokens.spacing_third).child(WARNING))
            .child(link);
        Some(element.into_any_element())
    }
}
