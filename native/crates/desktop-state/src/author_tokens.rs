use crate::Author;

const REMOVED: &str = "Removed";
const ADDED: &str = "Added";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RemovalDirection {
    Back,
    Forward,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuthorRemoval {
    pub authors: Vec<Author>,
    pub focused: Option<usize>,
    pub announcement: String,
}

pub fn remove_author(
    authors: &[Author],
    index: usize,
    direction: RemovalDirection,
) -> Option<AuthorRemoval> {
    let removed = authors.get(index)?;
    let remaining: Vec<Author> = authors
        .iter()
        .enumerate()
        .filter(|(position, _)| *position != index)
        .map(|(_, author)| author.clone())
        .collect();
    let is_last = index.saturating_add(1) == authors.len();
    let focused = match (remaining.len().checked_sub(1), direction) {
        (None, RemovalDirection::Back | RemovalDirection::Forward) => None,
        (Some(_), RemovalDirection::Back) => Some(index.saturating_sub(1)),
        (Some(_), RemovalDirection::Forward) if is_last => None,
        (Some(last), RemovalDirection::Forward) => Some(index.min(last)),
    };
    Some(AuthorRemoval {
        authors: remaining,
        focused,
        announcement: removed.announcement(REMOVED),
    })
}

pub fn added_announcement(author: &Author) -> String {
    author.announcement(ADDED)
}

pub const fn previous_focus(focused: Option<usize>, count: usize) -> Option<usize> {
    match focused {
        None => count.checked_sub(1),
        Some(index) => Some(index.saturating_sub(1)),
    }
}

pub const fn next_focus(focused: Option<usize>, count: usize) -> Option<usize> {
    match focused {
        Some(index) if index.saturating_add(1) < count => Some(index.saturating_add(1)),
        Some(_) | None => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{RemovalDirection, next_focus, previous_focus, remove_author};
    use crate::{Author, UnknownAuthor};

    fn authors(names: &[&str]) -> Vec<Author> {
        names
            .iter()
            .map(|name| {
                Author::Unknown(UnknownAuthor {
                    username: (*name).to_owned(),
                })
            })
            .collect()
    }

    #[test]
    fn backspace_moves_the_focus_to_the_previous_author() {
        let removal = remove_author(&authors(&["a", "b", "c"]), 1, RemovalDirection::Back).unwrap();
        assert_eq!(removal.authors, authors(&["a", "c"]));
        assert_eq!(removal.focused, Some(0));
        assert_eq!(removal.announcement, "Removed b");
        let first = remove_author(&authors(&["a", "b"]), 0, RemovalDirection::Back).unwrap();
        assert_eq!(first.focused, Some(0));
    }

    #[test]
    fn delete_keeps_the_index_or_returns_to_the_input_after_the_last_author() {
        let middle =
            remove_author(&authors(&["a", "b", "c"]), 1, RemovalDirection::Forward).unwrap();
        assert_eq!(middle.focused, Some(1));
        let last = remove_author(&authors(&["a", "b", "c"]), 2, RemovalDirection::Forward).unwrap();
        assert_eq!(last.focused, None);
        let only = remove_author(&authors(&["a"]), 0, RemovalDirection::Back).unwrap();
        assert_eq!(only.focused, None);
        assert_eq!(only.authors, authors(&[]));
        assert_eq!(
            remove_author(&authors(&["a"]), 3, RemovalDirection::Back),
            None
        );
    }

    #[test]
    fn arrows_walk_through_the_authors_and_back_to_the_input() {
        assert_eq!(previous_focus(None, 3), Some(2));
        assert_eq!(previous_focus(None, 0), None);
        assert_eq!(previous_focus(Some(2), 3), Some(1));
        assert_eq!(previous_focus(Some(0), 3), Some(0));
        assert_eq!(next_focus(Some(0), 3), Some(1));
        assert_eq!(next_focus(Some(2), 3), None);
        assert_eq!(next_focus(None, 3), None);
    }
}
