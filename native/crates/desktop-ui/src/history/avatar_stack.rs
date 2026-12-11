use desktop_kit::{Avatar, tokens::history as layout};
use desktop_state::CommitAuthor;
use gpui_kit::{IntoElement, ParentElement, Pixels, Styled, div};

const MAXIMUM_DISPLAYED: usize = 3;

fn minimum_width(count: usize) -> Pixels {
    match count {
        0 | 1 => layout::AVATAR_STACK_WIDTH_ONE,
        2 => layout::AVATAR_STACK_WIDTH_TWO,
        3 => layout::AVATAR_STACK_WIDTH_THREE,
        _ => layout::AVATAR_STACK_WIDTH_MORE,
    }
}

const fn displayed_count(count: usize) -> usize {
    if count > MAXIMUM_DISPLAYED + 1 {
        MAXIMUM_DISPLAYED
    } else {
        count
    }
}

pub(super) fn avatar_stack(authors: &[CommitAuthor]) -> impl IntoElement + use<> {
    let shown = displayed_count(authors.len());
    div()
        .flex()
        .flex_row()
        .flex_none()
        .h(layout::AVATAR_STACK_HEIGHT)
        .min_w(minimum_width(authors.len()))
        .children((0..shown).map(|_| {
            div()
                .flex_none()
                .mr(-layout::AVATAR_STACK_OVERLAP)
                .child(Avatar::new().size(layout::AVATAR_SIZE))
        }))
}

#[cfg(test)]
mod tests {
    use desktop_kit::tokens::history as layout;

    use super::{displayed_count, minimum_width};

    #[test]
    fn shows_at_most_four_avatars() {
        assert_eq!(displayed_count(1), 1);
        assert_eq!(displayed_count(4), 4);
        assert_eq!(displayed_count(5), 3);
        assert_eq!(minimum_width(2), layout::AVATAR_STACK_WIDTH_TWO);
        assert_eq!(minimum_width(7), layout::AVATAR_STACK_WIDTH_MORE);
    }
}
