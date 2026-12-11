use std::collections::{HashMap, HashSet};

use super::{
    color::{self, Color},
    css::Declaration,
};

const MAXIMUM_REFERENCE_DEPTH: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum TokenValue {
    Color(Color),
    Pixels(f32),
    Integer(u16),
    Milliseconds(u64),
    CubicBezier([f32; 4]),
    Border {
        width: f32,
        color: Color,
    },
    Shadow {
        offset: [f32; 2],
        blur: f32,
        spread: f32,
        color: Color,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum TokenKind {
    Color,
    Pixels,
    Integer,
    Milliseconds,
    CubicBezier,
    Border,
    Shadow,
}

impl TokenValue {
    pub(crate) const fn kind(self) -> TokenKind {
        match self {
            Self::Color(_) => TokenKind::Color,
            Self::Pixels(_) => TokenKind::Pixels,
            Self::Integer(_) => TokenKind::Integer,
            Self::Milliseconds(_) => TokenKind::Milliseconds,
            Self::CubicBezier(_) => TokenKind::CubicBezier,
            Self::Border { .. } => TokenKind::Border,
            Self::Shadow { .. } => TokenKind::Shadow,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Token {
    pub(crate) name: String,
    pub(crate) light: TokenValue,
    pub(crate) dark: TokenValue,
}

pub(crate) struct Themes {
    pub(crate) tokens: Vec<Token>,
    pub(crate) skipped: Vec<String>,
}

type Scope<'a> = HashMap<&'a str, &'a str>;

pub(crate) fn resolve_themes(light: &[Declaration], dark: &[Declaration]) -> Themes {
    let light_scope = scope(light);
    let mut dark_scope = light_scope.clone();
    dark_scope.extend(scope(dark));

    let mut seen = HashSet::new();
    let mut themes = Themes {
        tokens: Vec::new(),
        skipped: Vec::new(),
    };
    for declaration in light.iter().chain(dark) {
        let name = declaration.name.as_str();
        if !seen.insert(name) {
            continue;
        }
        match (typed(name, &light_scope), typed(name, &dark_scope)) {
            (Some(light), Some(dark)) if light.kind() == dark.kind() => {
                themes.tokens.push(Token {
                    name: name.to_owned(),
                    light,
                    dark,
                });
            }
            _ => themes.skipped.push(name.to_owned()),
        }
    }
    themes
}

fn scope(declarations: &[Declaration]) -> Scope<'_> {
    declarations
        .iter()
        .map(|declaration| (declaration.name.as_str(), declaration.value.as_str()))
        .collect()
}

fn typed(name: &str, scope: &Scope<'_>) -> Option<TokenValue> {
    classify(&substitute(scope.get(name)?, scope)?)
}

fn substitute(raw: &str, scope: &Scope<'_>) -> Option<String> {
    let mut text = raw.to_owned();
    for _ in 0..MAXIMUM_REFERENCE_DEPTH {
        let Some((before, after)) = text.split_once("var(") else {
            return Some(text);
        };
        let (reference, rest) = after.split_once(')')?;
        let replacement = scope.get(reference.trim())?;
        text = format!("{before}{replacement}{rest}");
    }
    None
}

fn classify(text: &str) -> Option<TokenValue> {
    let text = text.trim();
    color::parse(text)
        .map(TokenValue::Color)
        .or_else(|| pixels(text).map(TokenValue::Pixels))
        .or_else(|| calculation(text).map(TokenValue::Pixels))
        .or_else(|| text.parse().ok().map(TokenValue::Integer))
        .or_else(|| milliseconds(text).map(TokenValue::Milliseconds))
        .or_else(|| cubic_bezier(text).map(TokenValue::CubicBezier))
        .or_else(|| border(text))
        .or_else(|| shadow(text))
}

fn pixels(text: &str) -> Option<f32> {
    finite(text.strip_suffix("px")?)
}

fn finite(text: &str) -> Option<f32> {
    text.parse::<f32>().ok().filter(|value| value.is_finite())
}

fn calculation(text: &str) -> Option<f32> {
    let inner = text.strip_prefix("calc(")?.strip_suffix(')')?;
    let parts: Vec<&str> = inner.split_whitespace().collect();
    let [left, operator, right] = *parts.as_slice() else {
        return None;
    };
    let left = pixels(left)?;
    let right = finite(right)?;
    match operator {
        "*" => Some(left * right),
        "/" if right != 0.0 => Some(left / right),
        _ => None,
    }
}

fn milliseconds(text: &str) -> Option<u64> {
    text.strip_suffix("ms")?.parse().ok()
}

fn cubic_bezier(text: &str) -> Option<[f32; 4]> {
    let inner = text.strip_prefix("cubic-bezier(")?.strip_suffix(')')?;
    let points: Vec<f32> = inner
        .split(',')
        .map(|point| finite(point.trim()))
        .collect::<Option<_>>()?;
    <[f32; 4]>::try_from(points).ok()
}

fn length(text: &str) -> Option<f32> {
    if text == "0" {
        return Some(0.0);
    }
    pixels(text)
}

fn border(text: &str) -> Option<TokenValue> {
    let (width, rest) = text.split_once(' ')?;
    let color = rest.strip_prefix("solid ")?;
    Some(TokenValue::Border {
        width: length(width)?,
        color: color::parse(color.trim())?,
    })
}

fn shadow(text: &str) -> Option<TokenValue> {
    let mut lengths = Vec::new();
    let mut rest = text;
    while let Some((head, tail)) = rest.split_once(' ') {
        let Some(value) = length(head) else {
            break;
        };
        lengths.push(value);
        rest = tail.trim_start();
    }
    let (offset, blur, spread) = match *lengths.as_slice() {
        [x, y] => ([x, y], 0.0, 0.0),
        [x, y, blur] => ([x, y], blur, 0.0),
        [x, y, blur, spread] => ([x, y], blur, spread),
        _ => return None,
    };
    Some(TokenValue::Shadow {
        offset,
        blur,
        spread,
        color: color::parse(rest)?,
    })
}

#[cfg(test)]
mod tests {
    use super::{Color, Declaration, TokenValue, resolve_themes};

    fn declarations(pairs: &[(&str, &str)]) -> Vec<Declaration> {
        pairs
            .iter()
            .map(|(name, value)| Declaration {
                name: (*name).to_owned(),
                value: (*value).to_owned(),
            })
            .collect()
    }

    #[test]
    fn references_follow_the_theme_that_reads_them() {
        let light = declarations(&[("--text", "#000"), ("--button", "var(--text)")]);
        let dark = declarations(&[("--text", "#fff")]);
        let themes = resolve_themes(&light, &dark);
        let button = themes
            .tokens
            .iter()
            .find(|token| token.name == "--button")
            .unwrap();
        assert_ne!(button.light, button.dark);
    }

    #[test]
    fn evaluates_lengths_durations_and_curves() {
        let light = declarations(&[
            ("--spacing", "10px"),
            ("--spacing-third", "calc(var(--spacing) / 3)"),
            ("--z", "20"),
            ("--duration", "500ms"),
            ("--easing", "cubic-bezier(0.6, -0.28, 0.735, 0.045)"),
        ]);
        let themes = resolve_themes(&light, &[]);
        let values: Vec<TokenValue> = themes.tokens.iter().map(|token| token.light).collect();
        assert_eq!(
            values,
            vec![
                TokenValue::Pixels(10.0),
                TokenValue::Pixels(10.0 / 3.0),
                TokenValue::Integer(20),
                TokenValue::Milliseconds(500),
                TokenValue::CubicBezier([0.6, -0.28, 0.735, 0.045]),
            ]
        );
    }

    #[test]
    fn parses_borders_and_shadows() {
        let white = Color {
            red: 255,
            green: 255,
            blue: 255,
            alpha: 1.0,
        };
        let light = declarations(&[
            ("--border", "1px solid #fff"),
            ("--shadow", "0 2px 7px rgba(255, 255, 255, 1)"),
        ]);
        let themes = resolve_themes(&light, &[]);
        let values: Vec<TokenValue> = themes.tokens.iter().map(|token| token.light).collect();
        assert_eq!(
            values,
            vec![
                TokenValue::Border {
                    width: 1.0,
                    color: white,
                },
                TokenValue::Shadow {
                    offset: [0.0, 2.0],
                    blur: 7.0,
                    spread: 0.0,
                    color: white,
                },
            ]
        );
    }

    #[test]
    fn skips_untyped_and_mismatched_properties() {
        let light = declarations(&[("--border", "2px dashed #fff"), ("--outline", "none")]);
        let dark = declarations(&[("--outline", "#fff")]);
        let themes = resolve_themes(&light, &dark);
        assert_eq!(themes.tokens, Vec::new());
        assert_eq!(themes.skipped, vec!["--border", "--outline"]);
    }
}
