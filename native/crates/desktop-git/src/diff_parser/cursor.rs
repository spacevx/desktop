const LINE_FEED: char = '\n';

pub(super) struct LineCursor<'a> {
    text: &'a str,
    line_start: usize,
    line_end: Option<usize>,
}

impl<'a> LineCursor<'a> {
    pub(super) const fn new(text: &'a str) -> Self {
        Self {
            text,
            line_start: 0,
            line_end: None,
        }
    }

    pub(super) const fn line_end(&self) -> Option<usize> {
        self.line_end
    }

    fn next_line_start(&self) -> usize {
        self.line_end.map_or(0, |end| end + 1)
    }

    pub(super) fn advance(&mut self) -> bool {
        self.line_start = self.next_line_start();
        let Some(rest) = self.text.get(self.line_start..) else {
            return false;
        };
        if rest.is_empty() {
            return false;
        }
        let end = rest
            .find(LINE_FEED)
            .map_or(self.text.len(), |offset| self.line_start + offset);
        self.line_end = Some(end);
        self.line_start != end
    }

    pub(super) fn line(&self) -> &'a str {
        self.line_end
            .and_then(|end| self.text.get(self.line_start..end))
            .unwrap_or_default()
    }

    pub(super) fn read_line(&mut self) -> Option<&'a str> {
        self.advance().then(|| self.line())
    }

    pub(super) fn peek(&self) -> Option<u8> {
        self.text.as_bytes().get(self.next_line_start()).copied()
    }
}
