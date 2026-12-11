#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TokenClass {
    Keyword,
    Atom,
    Number,
    Def,
    Variable,
    AltVariable,
    Comment,
    Meta,
    String,
    AltString,
    Property,
    Qualifier,
    Type,
    Builtin,
    Bracket,
    Operator,
    Tag,
    Attribute,
    Link,
    Header,
    Quote,
}

impl TokenClass {
    pub const fn css_class(self) -> &'static str {
        match self {
            Self::Keyword => "cm-keyword",
            Self::Atom => "cm-atom",
            Self::Number => "cm-number",
            Self::Def => "cm-def",
            Self::Variable => "cm-variable",
            Self::AltVariable => "cm-variable-2",
            Self::Comment => "cm-comment",
            Self::Meta => "cm-meta",
            Self::String => "cm-string",
            Self::AltString => "cm-string-2",
            Self::Property => "cm-property",
            Self::Qualifier => "cm-qualifier",
            Self::Type => "cm-type",
            Self::Builtin => "cm-builtin",
            Self::Bracket => "cm-bracket",
            Self::Operator => "cm-operator",
            Self::Tag => "cm-tag",
            Self::Attribute => "cm-attribute",
            Self::Link => "cm-link",
            Self::Header => "cm-header",
            Self::Quote => "cm-quote",
        }
    }
}
