#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Image {
    pub contents: Vec<u8>,
    pub media_type: &'static str,
}

impl Image {
    pub const fn new(contents: Vec<u8>, media_type: &'static str) -> Self {
        Self {
            contents,
            media_type,
        }
    }

    pub const fn bytes(&self) -> usize {
        self.contents.len()
    }
}
