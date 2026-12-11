use std::collections::HashSet;

use super::{
    color::Color,
    value::{Token, TokenKind, TokenValue},
};

const DECIMAL_PRECISION: f32 = 10_000.0;

pub(crate) fn module(tokens: &[Token]) -> String {
    let mut lines = imports(tokens);
    lines.push("#[derive(Clone, Copy, Debug, PartialEq)]".to_owned());
    lines.push("pub struct Tokens {".to_owned());
    lines.extend(tokens.iter().map(|token| {
        format!(
            "pub {}: {},",
            field_name(&token.name),
            type_name(token.light.kind())
        )
    }));
    lines.push("}".to_owned());
    lines.extend(theme("LIGHT", tokens, |token| token.light));
    lines.extend(theme("DARK", tokens, |token| token.dark));
    lines.join("\n")
}

fn imports(tokens: &[Token]) -> Vec<String> {
    let kinds: HashSet<TokenKind> = tokens.iter().map(|token| token.light.kind()).collect();
    let has = |kind| kinds.contains(&kind);
    let has_translucent = tokens
        .iter()
        .flat_map(|token| [token.light, token.dark])
        .filter_map(color_of)
        .any(|color| color.alpha < 1.0);

    let mut lines = Vec::new();
    if has(TokenKind::Milliseconds) {
        lines.push("use std::time::Duration;".to_owned());
    }
    lines.push("use gpui_kit::{Pixels, Rgba, px};".to_owned());
    let mut local = vec!["opaque"];
    if has_translucent {
        local.push("translucent");
    }
    if has(TokenKind::CubicBezier) {
        local.push("CubicBezier");
    }
    if has(TokenKind::Border) {
        local.push("Border");
    }
    if has(TokenKind::Shadow) {
        local.push("Shadow");
    }
    lines.push(format!("use super::{{{}}};", local.join(", ")));
    lines
}

const fn color_of(value: TokenValue) -> Option<Color> {
    match value {
        TokenValue::Color(color)
        | TokenValue::Border { color, .. }
        | TokenValue::Shadow { color, .. } => Some(color),
        TokenValue::Pixels(_)
        | TokenValue::Integer(_)
        | TokenValue::Milliseconds(_)
        | TokenValue::CubicBezier(_) => None,
    }
}

fn theme(name: &str, tokens: &[Token], value: impl Fn(&Token) -> TokenValue) -> Vec<String> {
    let mut lines = vec![format!("pub(crate) static {name}: Tokens = Tokens {{")];
    lines.extend(
        tokens
            .iter()
            .map(|token| format!("{}: {},", field_name(&token.name), expression(value(token)))),
    );
    lines.push("};".to_owned());
    lines
}

fn field_name(property: &str) -> String {
    property.trim_start_matches('-').replace('-', "_")
}

const fn type_name(kind: TokenKind) -> &'static str {
    match kind {
        TokenKind::Color => "Rgba",
        TokenKind::Pixels => "Pixels",
        TokenKind::Integer => "u16",
        TokenKind::Milliseconds => "Duration",
        TokenKind::CubicBezier => "CubicBezier",
        TokenKind::Border => "Border",
        TokenKind::Shadow => "Shadow",
    }
}

fn expression(value: TokenValue) -> String {
    match value {
        TokenValue::Color(color) => color_expression(color),
        TokenValue::Pixels(pixels) => pixels_expression(pixels),
        TokenValue::Integer(integer) => integer.to_string(),
        TokenValue::Milliseconds(milliseconds) => format!("Duration::from_millis({milliseconds})"),
        TokenValue::CubicBezier(points) => {
            let [first_x, first_y, second_x, second_y] = points.map(rounded);
            format!("CubicBezier::new({first_x:?}, {first_y:?}, {second_x:?}, {second_y:?})")
        }
        TokenValue::Border { width, color } => format!(
            "Border::new({}, {})",
            pixels_expression(width),
            color_expression(color)
        ),
        TokenValue::Shadow {
            offset: [offset_x, offset_y],
            blur,
            spread,
            color,
        } => format!(
            "Shadow::new([{}, {}], {}, {}, {})",
            pixels_expression(offset_x),
            pixels_expression(offset_y),
            pixels_expression(blur),
            pixels_expression(spread),
            color_expression(color)
        ),
    }
}

fn color_expression(color: Color) -> String {
    let Color {
        red,
        green,
        blue,
        alpha,
    } = color;
    if alpha >= 1.0 {
        format!("opaque({red:#04x}, {green:#04x}, {blue:#04x})")
    } else {
        format!(
            "translucent({red:#04x}, {green:#04x}, {blue:#04x}, {:?})",
            rounded(alpha)
        )
    }
}

fn pixels_expression(pixels: f32) -> String {
    format!("px({:?})", rounded(pixels))
}

fn rounded(value: f32) -> f32 {
    (value * DECIMAL_PRECISION).round() / DECIMAL_PRECISION
}
