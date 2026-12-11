use desktop_state::RemovalDirection;
use gpui_kit::{Context, KeyDownEvent, Window};

use super::{AuthorInputView, Completions};

const LEFT_KEY: &str = "left";
const RIGHT_KEY: &str = "right";
const UP_KEY: &str = "up";
const DOWN_KEY: &str = "down";
const BACKSPACE_KEY: &str = "backspace";
const DELETE_KEY: &str = "delete";
const ENTER_KEY: &str = "enter";
const TAB_KEY: &str = "tab";
const ESCAPE_KEY: &str = "escape";
const SPACE_KEY: &str = "space";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Movement {
    Up,
    Down,
}

fn moved_row(completions: &Completions, movement: Movement) -> Option<usize> {
    let last = completions.hits.len().checked_sub(1)?;
    let next = match (completions.selected, movement) {
        (None, Movement::Down) => 0,
        (None, Movement::Up) => last,
        (Some(row), Movement::Down) => row.checked_add(1).filter(|row| *row <= last)?,
        (Some(row), Movement::Up) => row.checked_sub(1)?,
    };
    Some(next)
}

impl AuthorInputView {
    pub(super) fn on_input_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self.on_completion_key(event, window, cx) {
            return cx.stop_propagation();
        }
        let input = self.input.read(cx);
        let is_at_start = input.cursor() == 0 && input.selected_range().is_empty();
        let is_at_end = input.cursor() == input.value().len();
        match event.keystroke.key.as_str() {
            LEFT_KEY | BACKSPACE_KEY if is_at_start && !self.authors.is_empty() => {
                self.focus_previous_author(window, cx);
                cx.stop_propagation();
            }
            SPACE_KEY
                if is_at_end
                    && event.keystroke.modifiers.number_of_modifiers() == 0
                    && !self.value(cx).trim().is_empty() =>
            {
                self.insert_typed(window, cx);
                cx.stop_propagation();
            }
            _ => {}
        }
    }

    fn on_completion_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> bool {
        let Some(completions) = self
            .completions
            .as_ref()
            .filter(|open| !open.hits.is_empty())
        else {
            return false;
        };
        let movement = match event.keystroke.key.as_str() {
            UP_KEY => Movement::Up,
            DOWN_KEY => Movement::Down,
            ENTER_KEY | TAB_KEY if !event.keystroke.modifiers.shift => {
                let Some(row) = completions.selected else {
                    return false;
                };
                self.insert_at(row, window, cx);
                return true;
            }
            ESCAPE_KEY => {
                self.completions = None;
                cx.notify();
                return true;
            }
            _ => return false,
        };
        if let Some(row) = moved_row(completions, movement) {
            self.select_completion(Some(row), cx);
        }
        true
    }

    pub(super) fn on_chip_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(index) = self.focused_author else {
            return;
        };
        match event.keystroke.key.as_str() {
            LEFT_KEY => self.focus_previous_author(window, cx),
            RIGHT_KEY => self.focus_next_author(window, cx),
            BACKSPACE_KEY => self.remove(index, RemovalDirection::Back, window, cx),
            DELETE_KEY => self.remove(index, RemovalDirection::Forward, window, cx),
            _ => return,
        }
        cx.stop_propagation();
    }
}

#[cfg(test)]
mod tests {
    use desktop_state::UserHit;

    use super::{Movement, moved_row};
    use crate::co_authors::author_input::Completions;

    fn completions(count: usize, selected: Option<usize>) -> Completions {
        Completions {
            hits: (0..count)
                .map(|index| UserHit::Unknown {
                    username: index.to_string(),
                })
                .collect(),
            selected,
        }
    }

    #[test]
    fn arrows_move_the_selection_without_wrapping() {
        assert_eq!(moved_row(&completions(3, None), Movement::Down), Some(0));
        assert_eq!(moved_row(&completions(3, None), Movement::Up), Some(2));
        assert_eq!(moved_row(&completions(3, Some(1)), Movement::Down), Some(2));
        assert_eq!(moved_row(&completions(3, Some(2)), Movement::Down), None);
        assert_eq!(moved_row(&completions(3, Some(0)), Movement::Up), None);
        assert_eq!(moved_row(&completions(0, None), Movement::Down), None);
    }
}
