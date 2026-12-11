use syntect::parsing::Scope;

use crate::{TokenClass, language::Dialect};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Outcome {
    Styled(TokenClass),
    Unstyled,
}

impl Outcome {
    const fn class(self) -> Option<TokenClass> {
        match self {
            Self::Styled(class) => Some(class),
            Self::Unstyled => None,
        }
    }
}

struct Rule {
    dialect: Option<Dialect>,
    scope: &'static str,
    outcome: Outcome,
}

const fn rule(scope: &'static str, class: TokenClass) -> Rule {
    Rule {
        dialect: None,
        scope,
        outcome: Outcome::Styled(class),
    }
}

const fn only(dialect: Dialect, scope: &'static str, class: TokenClass) -> Rule {
    Rule {
        dialect: Some(dialect),
        scope,
        outcome: Outcome::Styled(class),
    }
}

const fn unstyled(dialect: Dialect, scope: &'static str) -> Rule {
    Rule {
        dialect: Some(dialect),
        scope,
        outcome: Outcome::Unstyled,
    }
}

const ENCLOSING_RULES: &[Rule] = &[
    rule("comment", TokenClass::Comment),
    only(Dialect::Script, "meta.mapping.key", TokenClass::Property),
    only(
        Dialect::Script,
        "meta.object-literal.key",
        TokenClass::Property,
    ),
];

const RULES: &[Rule] = &[
    only(Dialect::Css, "support.type.property-name", TokenClass::Atom),
    only(Dialect::Css, "meta.property-name", TokenClass::Atom),
    only(
        Dialect::Css,
        "support.type.custom-property",
        TokenClass::AltVariable,
    ),
    only(
        Dialect::Css,
        "entity.other.attribute-name.class",
        TokenClass::Qualifier,
    ),
    only(Dialect::Shell, "support.function", TokenClass::Atom),
    only(Dialect::Script, "support.type", TokenClass::Variable),
    only(Dialect::Script, "entity.name.type", TokenClass::Variable),
    only(
        Dialect::Script,
        "punctuation.definition.template-expression",
        TokenClass::AltString,
    ),
    unstyled(Dialect::Script, "meta.template.expression"),
    only(Dialect::Toml, "entity.name.tag", TokenClass::Property),
    only(Dialect::Toml, "entity.name", TokenClass::AltVariable),
    only(Dialect::Yaml, "entity.name.tag", TokenClass::Atom),
    unstyled(Dialect::Yaml, "string.unquoted"),
    only(Dialect::CMake, "support.function", TokenClass::Atom),
    only(Dialect::CMake, "entity.name.function", TokenClass::Atom),
    rule("string.regexp", TokenClass::AltString),
    rule("string.template", TokenClass::AltString),
    rule("string", TokenClass::String),
    rule("constant.character.escape", TokenClass::AltString),
    rule("constant.numeric", TokenClass::Number),
    rule("constant", TokenClass::Atom),
    rule("support.constant", TokenClass::Atom),
    rule("keyword.operator.word", TokenClass::Keyword),
    rule("keyword.operator.logical.python", TokenClass::Keyword),
    rule("keyword.operator", TokenClass::Operator),
    rule("keyword", TokenClass::Keyword),
    rule("storage.type.function.arrow", TokenClass::Operator),
    rule("storage", TokenClass::Keyword),
    rule("variable.language", TokenClass::Keyword),
    rule("variable.parameter", TokenClass::Def),
    rule("variable.function", TokenClass::Variable),
    rule("variable.other.member", TokenClass::Property),
    rule("variable.other.property", TokenClass::Property),
    rule("variable.other.object.property", TokenClass::Property),
    rule("support.type.property-name", TokenClass::Property),
    rule("support.function", TokenClass::Builtin),
    rule("support.class", TokenClass::Variable),
    rule("support.type", TokenClass::Type),
    rule("entity.name.tag", TokenClass::Tag),
    rule("punctuation.definition.tag", TokenClass::Tag),
    rule("entity.other.attribute-name", TokenClass::Attribute),
    rule("entity.name.section", TokenClass::Header),
    rule("markup.heading", TokenClass::Header),
    rule("entity.name", TokenClass::Def),
    rule("markup.quote", TokenClass::Quote),
    rule("markup.underline.link", TokenClass::Link),
    rule("markup.raw", TokenClass::Comment),
    rule("meta.annotation", TokenClass::Meta),
    rule("meta.decorator", TokenClass::Meta),
    rule("meta.preprocessor", TokenClass::Meta),
];

struct CompiledRule {
    dialect: Option<Dialect>,
    scope: Scope,
    outcome: Outcome,
}

impl CompiledRule {
    fn matches(&self, scope: Scope, dialect: Dialect) -> bool {
        self.dialect.is_none_or(|only| only == dialect) && self.scope.is_prefix_of(scope)
    }
}

fn compile(rules: &[Rule]) -> Vec<CompiledRule> {
    rules
        .iter()
        .filter_map(|rule| {
            Scope::new(rule.scope).ok().map(|scope| CompiledRule {
                dialect: rule.dialect,
                scope,
                outcome: rule.outcome,
            })
        })
        .collect()
}

pub(crate) struct ScopeRules {
    enclosing: Vec<CompiledRule>,
    rules: Vec<CompiledRule>,
}

impl ScopeRules {
    pub(crate) fn new() -> Self {
        Self {
            enclosing: compile(ENCLOSING_RULES),
            rules: compile(RULES),
        }
    }

    fn enclosing_outcome(&self, stack: &[Scope], dialect: Dialect) -> Option<Outcome> {
        self.enclosing
            .iter()
            .find(|rule| stack.iter().any(|scope| rule.matches(*scope, dialect)))
            .map(|rule| rule.outcome)
    }

    fn outcome_of(&self, scope: Scope, dialect: Dialect) -> Option<Outcome> {
        self.rules
            .iter()
            .find(|rule| rule.matches(scope, dialect))
            .map(|rule| rule.outcome)
    }

    pub(crate) fn classify(&self, stack: &[Scope], dialect: Dialect) -> Option<TokenClass> {
        self.enclosing_outcome(stack, dialect)
            .or_else(|| {
                stack
                    .iter()
                    .rev()
                    .find_map(|scope| self.outcome_of(*scope, dialect))
            })
            .and_then(Outcome::class)
    }
}
#[cfg(test)]
mod tests {
    use syntect::parsing::Scope;

    use super::{ENCLOSING_RULES, RULES, ScopeRules};
    use crate::{TokenClass, language::Dialect};

    fn classify(scopes: &[&str], dialect: Dialect) -> Option<TokenClass> {
        let stack: Vec<Scope> = scopes
            .iter()
            .map(|name| Scope::new(name).unwrap())
            .collect();
        ScopeRules::new().classify(&stack, dialect)
    }

    #[test]
    fn compiles_every_rule() {
        let rules = ScopeRules::new();
        assert_eq!(rules.rules.len(), RULES.len());
        assert_eq!(rules.enclosing.len(), ENCLOSING_RULES.len());
    }

    #[test]
    fn prefers_the_innermost_scope_with_a_rule() {
        let stack = ["source.ts", "meta.block.ts", "string.quoted.double.ts"];
        assert_eq!(classify(&stack, Dialect::Script), Some(TokenClass::String));
        let escape = [
            "source.rust",
            "string.quoted.double.rust",
            "constant.character.escape.rust",
        ];
        assert_eq!(
            classify(&escape, Dialect::Generic),
            Some(TokenClass::AltString)
        );
        let punctuation = [
            "source.rust",
            "string.quoted.double.rust",
            "punctuation.definition.string.begin.rust",
        ];
        assert_eq!(
            classify(&punctuation, Dialect::Generic),
            Some(TokenClass::String)
        );
    }

    #[test]
    fn colours_everything_inside_a_comment_as_a_comment() {
        let stack = [
            "source.js",
            "comment.block.documentation.js",
            "storage.type.class.jsdoc",
        ];
        assert_eq!(classify(&stack, Dialect::Script), Some(TokenClass::Comment));
    }

    #[test]
    fn applies_the_mode_specific_rules_of_the_stylesheet() {
        let property = [
            "source.css",
            "meta.property-list.css",
            "support.type.property-name.css",
        ];
        assert_eq!(classify(&property, Dialect::Css), Some(TokenClass::Atom));
        let key = [
            "source.json",
            "meta.mapping.key.json",
            "support.type.property-name.json",
        ];
        assert_eq!(classify(&key, Dialect::Script), Some(TokenClass::Property));
        let primitive = ["source.ts", "support.type.primitive.ts"];
        assert_eq!(
            classify(&primitive, Dialect::Script),
            Some(TokenClass::Variable)
        );
        assert_eq!(
            classify(&primitive, Dialect::Generic),
            Some(TokenClass::Type)
        );
    }

    #[test]
    fn leaves_plain_source_unclassified() {
        assert_eq!(classify(&["source.rust"], Dialect::Generic), None);
        assert_eq!(
            classify(&["source.rust", "meta.function.rust"], Dialect::Generic),
            None
        );
        let plain = ["source.yaml", "string.unquoted.plain.out.yaml"];
        assert_eq!(classify(&plain, Dialect::Yaml), None);
    }
}
