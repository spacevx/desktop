use std::rc::Rc;

use desktop_models::DiffSelection;
use desktop_state::{
    AppState, DiffBody, DiffLayout, DiffOptions, DiffRow, LineDrag, TextDiffRows,
    WhitespaceVisibility, group_range_type,
};
use gpui_kit::{Context, Window};

use super::{
    ChangesPane,
    diff_menu::{self, MenuAction},
    row_events::{
        DiffColumn, HintAnchor, HintTarget, Interactivity, LineTarget, PointerZone, RowEvent,
        RowHandler,
    },
    text_diff,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum OptionsPopover {
    #[default]
    Closed,
    Open,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Interaction {
    pub(super) drag: Option<LineDrag>,
    pub(super) hovered_group: Option<usize>,
    pub(super) hint: Option<HintTarget>,
    pub(super) options: DiffOptions,
    pub(super) popover: OptionsPopover,
}

impl Interaction {
    pub(super) const fn interactivity(&self) -> Interactivity {
        match self.options.whitespace {
            WhitespaceVisibility::Shown => Interactivity::Selectable,
            WhitespaceVisibility::Hidden => Interactivity::Hinted,
        }
    }
}

impl ChangesPane {
    pub(super) fn row_handler(cx: &Context<'_, Self>) -> RowHandler {
        let entity = cx.weak_entity();
        Rc::new(move |event, window, cx| {
            entity
                .update(cx, |this, cx| this.on_row_event(event, window, cx))
                .ok();
        })
    }

    pub(super) fn text_rows(&self) -> Option<&TextDiffRows> {
        match &self.shown.as_ref()?.body {
            DiffBody::Text(text) => Some(text),
            DiffBody::Empty(_)
            | DiffBody::Binary
            | DiffBody::TooLarge
            | DiffBody::Unrenderable
            | DiffBody::Image(_)
            | DiffBody::Submodule(_) => None,
        }
    }

    fn row_at(&self, target: LineTarget) -> Option<&DiffRow> {
        let text = self.text_rows()?;
        match self.interaction.options.layout {
            DiffLayout::Unified => text.rows.get(target.row),
            DiffLayout::SideBySide => {
                let split = text.split_rows.get(target.row)?;
                let index = match target.column {
                    DiffColumn::Before => split.before,
                    DiffColumn::After => split.after,
                }?;
                text.rows.get(index)
            }
        }
    }

    fn selection(&self) -> Option<&DiffSelection> {
        self.shown.as_ref().map(|shown| &shown.file.selection)
    }

    fn on_row_event(&mut self, event: RowEvent, window: &mut Window, cx: &mut Context<'_, Self>) {
        match event {
            RowEvent::LineDown(target) => self.start_drag(target, cx),
            RowEvent::PointerMove { target, zone } => self.track_pointer(target, zone, cx),
            RowEvent::HunkDown(target) => self.toggle_group(target, cx),
            RowEvent::Hint { hint, is_open } => self.set_hint(hint, is_open, cx),
            RowEvent::ShowWhitespace => {
                self.interaction.hint = None;
                self.set_whitespace(WhitespaceVisibility::Shown, cx);
            }
            RowEvent::LineMenu(target) => {
                self.open_discard_menu(target, HintAnchor::LineNumber, window, cx);
            }
            RowEvent::HunkMenu(target) => {
                self.open_discard_menu(target, HintAnchor::HunkHandle, window, cx);
            }
            RowEvent::Expand {
                hunk_index,
                expansion,
            } => self.expand_hunk(hunk_index, expansion, cx),
            RowEvent::ExpansionMenu => {
                Self::open_menu(diff_menu::expansion_entries(self.expand_menu()), window, cx);
            }
            RowEvent::TextMenu => {
                Self::open_menu(diff_menu::text_entries(self.expand_menu()), window, cx);
            }
        }
    }

    fn start_drag(&mut self, target: LineTarget, cx: &mut Context<'_, Self>) {
        let line = self.row_at(target).and_then(|row| row.diff_line);
        let drag = line
            .zip(self.selection())
            .map(|(line, selection)| LineDrag::start(line, selection.is_selected(line)));
        if drag.is_some() {
            self.interaction.drag = drag;
            cx.notify();
        }
    }

    fn track_pointer(&mut self, target: LineTarget, zone: PointerZone, cx: &mut Context<'_, Self>) {
        let hovered = match zone {
            PointerZone::HunkHandle => self
                .row_at(target)
                .and_then(|row| row.group)
                .map(|group| group.first_line),
            PointerZone::Line => None,
        };
        let line = self.row_at(target).and_then(|row| row.diff_line);
        let drag = match (self.interaction.drag, line) {
            (Some(drag), Some(line)) => Some(drag.extended_to(line)),
            (drag, _) => drag,
        };
        if hovered != self.interaction.hovered_group || drag != self.interaction.drag {
            self.interaction.hovered_group = hovered;
            self.interaction.drag = drag;
            cx.notify();
        }
    }

    pub(super) fn clear_hover(&mut self, cx: &mut Context<'_, Self>) {
        if self.interaction.hovered_group.take().is_some() {
            cx.notify();
        }
    }

    pub(super) fn finish_drag(&mut self, cx: &mut Context<'_, Self>) {
        let Some(drag) = self.interaction.drag.take() else {
            return;
        };
        if let Some(selection) = self.selection().map(|selection| drag.applied_to(selection)) {
            self.store_selection(selection, cx);
        }
        cx.notify();
    }

    fn toggle_group(&mut self, target: LineTarget, cx: &mut Context<'_, Self>) {
        let Some(row) = self.row_at(target) else {
            return;
        };
        let (Some(group), Some(line)) = (row.group, row.diff_line) else {
            return;
        };
        let Some(selection) = self.selection() else {
            return;
        };
        let is_selected = !selection.is_selected(line);
        let selection =
            selection.with_range_selection(group.first_line, group.line_count, is_selected);
        self.store_selection(selection, cx);
    }

    fn store_selection(&self, selection: DiffSelection, cx: &mut Context<'_, Self>) {
        let Some(id) = self.shown.as_ref().map(|shown| shown.file.id()) else {
            return;
        };
        self.repository.update(cx, |repository, cx| {
            repository.set_file_selection(&id, selection, cx);
        });
    }

    fn set_hint(&mut self, hint: HintTarget, is_open: bool, cx: &mut Context<'_, Self>) {
        let next = if is_open {
            Some(hint)
        } else {
            self.interaction.hint.filter(|current| *current != hint)
        };
        if next != self.interaction.hint {
            self.interaction.hint = next;
            cx.notify();
        }
    }

    fn open_discard_menu(
        &mut self,
        target: LineTarget,
        anchor: HintAnchor,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) {
        match self.interaction.interactivity() {
            Interactivity::Hinted => {
                self.set_hint(HintTarget { target, anchor }, true, cx);
                return;
            }
            Interactivity::Selectable => {}
            Interactivity::ReadOnly => return,
        }
        let entries = self.row_at(target).and_then(|row| {
            let group = row.group?;
            let range_type = group_range_type(&self.text_rows()?.rows, group.first_line)?;
            let (from, length) = match anchor {
                HintAnchor::LineNumber => (row.diff_line?, 1),
                HintAnchor::HunkHandle => (group.first_line, group.line_count),
            };
            Some(diff_menu::discard_entries(range_type, from, length))
        });
        if let Some(entries) = entries {
            Self::open_menu(entries, window, cx);
        }
    }

    fn open_menu(entries: Vec<diff_menu::MenuEntry>, window: &Window, cx: &mut Context<'_, Self>) {
        let entity = cx.weak_entity();
        diff_menu::show(
            entries,
            move |action, cx| {
                entity
                    .update(cx, |this, cx| match action {
                        MenuAction::ExpandWholeFile => this.expand_whole_file(cx),
                        MenuAction::CollapseExpandedLines => this.collapse_expanded_lines(cx),
                        MenuAction::Discard { from, length } => {
                            this.discard_lines(from, length, cx);
                        }
                    })
                    .ok();
            },
            window,
            cx,
        );
    }

    fn discard_lines(&self, from: usize, length: usize, cx: &mut Context<'_, Self>) {
        let Some(shown) = &self.shown else {
            return;
        };
        let id = shown.file.id();
        let selection = shown
            .file
            .selection
            .with_select_none()
            .with_range_selection(from, length, true);
        let repository = self.repository.clone();
        AppState::global(cx)
            .update(cx, |state, cx| {
                state.request_discard_selection(&repository, &id, selection, cx)
            })
            .detach();
    }

    pub(super) fn set_whitespace(
        &self,
        whitespace: WhitespaceVisibility,
        cx: &mut Context<'_, Self>,
    ) {
        self.repository.update(cx, |repository, cx| {
            repository.set_whitespace_visibility(whitespace, cx);
        });
    }

    pub(super) fn set_layout(layout: DiffLayout, cx: &mut Context<'_, Self>) {
        DiffOptions::set_layout(layout, cx);
    }

    pub(super) fn set_options_popover(
        &mut self,
        popover: OptionsPopover,
        cx: &mut Context<'_, Self>,
    ) {
        if self.interaction.popover != popover {
            self.interaction.popover = popover;
            cx.notify();
        }
    }

    pub(super) fn apply_options(&mut self, cx: &mut Context<'_, Self>) {
        let options = DiffOptions::get(cx);
        let previous = self.interaction.options;
        if previous == options {
            return;
        }
        self.interaction = Interaction {
            options,
            popover: self.interaction.popover,
            ..Interaction::default()
        };
        if previous.layout != options.layout
            && let Some(shown) = &self.shown
        {
            self.reset_rows(text_diff::row_count(&shown.body, options.layout), false);
        }
        cx.notify();
    }
}
