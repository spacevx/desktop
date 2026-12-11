#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TerminalColor {
    #[default]
    Default,
    Indexed(u8),
    Rgb(u8, u8, u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TerminalAttribute {
    Bold,
    Dim,
    Italic,
    Underline,
    Inverse,
}

impl TerminalAttribute {
    const fn mask(self) -> u8 {
        match self {
            Self::Bold => 0b0_0001,
            Self::Dim => 0b0_0010,
            Self::Italic => 0b0_0100,
            Self::Underline => 0b0_1000,
            Self::Inverse => 0b1_0000,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct TerminalAttributes(u8);

impl TerminalAttributes {
    pub const fn contains(self, attribute: TerminalAttribute) -> bool {
        self.0 & attribute.mask() != 0
    }

    pub const fn insert(&mut self, attribute: TerminalAttribute) {
        self.0 |= attribute.mask();
    }

    pub const fn remove(&mut self, attribute: TerminalAttribute) {
        self.0 &= !attribute.mask();
    }

    #[must_use]
    pub const fn with(mut self, attribute: TerminalAttribute) -> Self {
        self.insert(attribute);
        self
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct TerminalStyle {
    pub foreground: TerminalColor,
    pub background: TerminalColor,
    pub attributes: TerminalAttributes,
}

impl TerminalStyle {
    pub const fn has(&self, attribute: TerminalAttribute) -> bool {
        self.attributes.contains(attribute)
    }

    pub(super) fn blank(self) -> Self {
        Self {
            background: self.background,
            ..Self::default()
        }
    }
}
