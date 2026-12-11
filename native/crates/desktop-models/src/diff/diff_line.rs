#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DiffLineType {
    Context,
    Add,
    Delete,
    Hunk,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct DiffLine {
    pub text: String,
    pub line_type: DiffLineType,
    pub original_line_number: Option<usize>,
    pub old_line_number: Option<usize>,
    pub new_line_number: Option<usize>,
    pub has_no_trailing_newline: bool,
}

impl DiffLine {
    pub const fn new(
        text: String,
        line_type: DiffLineType,
        original_line_number: Option<usize>,
        old_line_number: Option<usize>,
        new_line_number: Option<usize>,
    ) -> Self {
        Self {
            text,
            line_type,
            original_line_number,
            old_line_number,
            new_line_number,
            has_no_trailing_newline: false,
        }
    }

    #[must_use]
    pub fn with_no_trailing_newline(mut self, has_no_trailing_newline: bool) -> Self {
        self.has_no_trailing_newline = has_no_trailing_newline;
        self
    }

    pub const fn is_includeable_line(&self) -> bool {
        matches!(self.line_type, DiffLineType::Add | DiffLineType::Delete)
    }

    pub fn content(&self) -> &str {
        let mut characters = self.text.chars();
        characters.next();
        characters.as_str()
    }
}

#[cfg(test)]
mod tests {
    use super::{DiffLine, DiffLineType};

    #[test]
    fn exposes_the_content_without_the_line_marker() {
        let line = DiffLine::new(
            "+added".to_owned(),
            DiffLineType::Add,
            Some(1),
            None,
            Some(1),
        );
        assert_eq!(line.content(), "added");
        assert!(line.is_includeable_line());
        let empty = DiffLine::new(
            String::new(),
            DiffLineType::Context,
            Some(2),
            Some(1),
            Some(2),
        );
        assert_eq!(empty.content(), "");
        assert!(!empty.is_includeable_line());
    }

    #[test]
    fn marks_a_line_without_trailing_newline() {
        let line = DiffLine::new(
            "-old".to_owned(),
            DiffLineType::Delete,
            Some(1),
            Some(1),
            None,
        );
        assert!(!line.has_no_trailing_newline);
        let marked = line.clone().with_no_trailing_newline(true);
        assert!(marked.has_no_trailing_newline);
        assert_ne!(line, marked);
        assert_eq!(line, marked.with_no_trailing_newline(false));
    }
}
