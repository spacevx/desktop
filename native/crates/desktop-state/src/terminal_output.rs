use std::collections::VecDeque;

use gpui_kit::{Context, EventEmitter};

pub const TERMINAL_OUTPUT_CAPACITY: usize = 256 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TerminalChunk(pub Vec<u8>);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TerminalOutput {
    chunks: VecDeque<String>,
    length: usize,
    capacity: usize,
}

impl Default for TerminalOutput {
    fn default() -> Self {
        Self::with_capacity(TERMINAL_OUTPUT_CAPACITY)
    }
}

impl EventEmitter<TerminalChunk> for TerminalOutput {}

impl TerminalOutput {
    pub const fn with_capacity(capacity: usize) -> Self {
        Self {
            chunks: VecDeque::new(),
            length: 0,
            capacity,
        }
    }

    pub fn push(&mut self, chunk: &[u8]) {
        let text = String::from_utf8_lossy(chunk).into_owned();
        self.length += text.chars().count();
        self.chunks.push_back(text);
        while self.length > self.capacity {
            let Some(first) = self.chunks.pop_front() else {
                break;
            };
            let first_length = first.chars().count();
            let overrun = self.length - self.capacity;
            if overrun >= first_length {
                self.length -= first_length;
            } else {
                self.chunks
                    .push_front(first.chars().skip(overrun).collect());
                self.length -= overrun;
            }
        }
    }

    pub fn append(&mut self, chunk: Vec<u8>, cx: &mut Context<'_, Self>) {
        self.push(&chunk);
        cx.emit(TerminalChunk(chunk));
        cx.notify();
    }

    pub fn chunks(&self) -> impl Iterator<Item = &str> {
        self.chunks.iter().map(String::as_str)
    }

    pub fn text(&self) -> String {
        self.chunks().collect()
    }

    pub const fn len(&self) -> usize {
        self.length
    }

    pub const fn is_empty(&self) -> bool {
        self.length == 0
    }
}

#[cfg(test)]
mod tests {
    use super::TerminalOutput;

    #[test]
    fn keeps_every_chunk_under_the_capacity() {
        let mut output = TerminalOutput::with_capacity(10);
        output.push(b"abc");
        output.push(b"def");
        assert_eq!(output.text(), "abcdef");
        assert_eq!(output.len(), 6);
    }

    #[test]
    fn drops_whole_chunks_then_trims_the_first_one() {
        let mut output = TerminalOutput::with_capacity(5);
        output.push(b"abc");
        output.push(b"def");
        assert_eq!(output.text(), "bcdef");
        output.push(b"ghijk");
        assert_eq!(output.text(), "ghijk");
        assert_eq!(output.chunks().count(), 1);
        output.push("\u{e9}\u{e8}".as_bytes());
        assert_eq!(output.text(), "ijk\u{e9}\u{e8}");
        assert_eq!(output.len(), 5);
    }
}
