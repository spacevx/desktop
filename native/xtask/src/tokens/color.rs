#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Color {
    pub(crate) red: u8,
    pub(crate) green: u8,
    pub(crate) blue: u8,
    pub(crate) alpha: f32,
}

const ONE_THIRD: f32 = 1.0 / 3.0;

pub(crate) fn parse(text: &str) -> Option<Color> {
    match text {
        "black" => return Some(opaque(0, 0, 0)),
        "white" => return Some(opaque(255, 255, 255)),
        "transparent" => {
            return Some(Color {
                alpha: 0.0,
                ..opaque(0, 0, 0)
            });
        }
        _ => {}
    }
    if let Some(digits) = text.strip_prefix('#') {
        return hexadecimal(digits);
    }
    let (name, arguments) = function_call(text)?;
    match name {
        "rgb" | "rgba" => rgb(&arguments),
        "hsl" | "hsla" => hsl(&arguments),
        _ => None,
    }
}

const fn opaque(red: u8, green: u8, blue: u8) -> Color {
    Color {
        red,
        green,
        blue,
        alpha: 1.0,
    }
}

fn function_call(text: &str) -> Option<(&str, Vec<&str>)> {
    let (name, rest) = text.split_once('(')?;
    let inner = rest.strip_suffix(')')?;
    if inner.contains(['(', ')']) {
        return None;
    }
    let arguments = inner
        .split(|character: char| character == ',' || character == '/' || character.is_whitespace())
        .filter(|argument| !argument.is_empty())
        .collect();
    Some((name, arguments))
}

fn hexadecimal(digits: &str) -> Option<Color> {
    let expanded: String = match digits.len() {
        3 | 4 => digits.chars().flat_map(|digit| [digit, digit]).collect(),
        6 | 8 => digits.to_owned(),
        _ => return None,
    };
    let channel = |start: usize| {
        expanded
            .get(start..start + 2)
            .and_then(|pair| u8::from_str_radix(pair, 16).ok())
    };
    let alpha = if expanded.len() == 8 {
        f32::from(channel(6)?) / 255.0
    } else {
        1.0
    };
    Some(Color {
        red: channel(0)?,
        green: channel(2)?,
        blue: channel(4)?,
        alpha,
    })
}

fn rgb(arguments: &[&str]) -> Option<Color> {
    let (red, green, blue, alpha) = split_alpha(arguments)?;
    Some(Color {
        red: red.parse().ok()?,
        green: green.parse().ok()?,
        blue: blue.parse().ok()?,
        alpha: alpha.map_or(Some(1.0), unit_interval)?,
    })
}

fn hsl(arguments: &[&str]) -> Option<Color> {
    let (hue, saturation, lightness, alpha) = split_alpha(arguments)?;
    let hue = hue
        .trim_end_matches("deg")
        .parse::<f32>()
        .ok()?
        .rem_euclid(360.0)
        / 360.0;
    let saturation = unit_interval(saturation)?;
    let lightness = unit_interval(lightness)?;
    let upper = if lightness <= 0.5 {
        lightness * (1.0 + saturation)
    } else {
        lightness + saturation - lightness * saturation
    };
    let lower = 2.0 * lightness - upper;
    Some(Color {
        red: hue_channel(lower, upper, hue + ONE_THIRD),
        green: hue_channel(lower, upper, hue),
        blue: hue_channel(lower, upper, hue - ONE_THIRD),
        alpha: alpha.map_or(Some(1.0), unit_interval)?,
    })
}

fn split_alpha<'a>(arguments: &[&'a str]) -> Option<(&'a str, &'a str, &'a str, Option<&'a str>)> {
    match *arguments {
        [first, second, third] => Some((first, second, third, None)),
        [first, second, third, alpha] => Some((first, second, third, Some(alpha))),
        _ => None,
    }
}

fn unit_interval(text: &str) -> Option<f32> {
    match text.strip_suffix('%') {
        Some(percentage) => percentage.parse::<f32>().ok().map(|value| value / 100.0),
        None => text.parse().ok(),
    }
}

fn hue_channel(lower: f32, upper: f32, hue: f32) -> u8 {
    let hue = hue.rem_euclid(1.0);
    let value = if hue < 1.0 / 6.0 {
        lower + (upper - lower) * 6.0 * hue
    } else if hue < 0.5 {
        upper
    } else if hue < 2.0 * ONE_THIRD {
        lower + (upper - lower) * (2.0 * ONE_THIRD - hue) * 6.0
    } else {
        lower
    };
    rounded_byte(value * 255.0)
}

#[expect(
    clippy::as_conversions,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the value is clamped to the u8 range and std has no checked float to integer conversion"
)]
fn rounded_byte(value: f32) -> u8 {
    value.round().clamp(0.0, 255.0) as u8
}

#[cfg(test)]
mod tests {
    use super::{Color, parse};

    fn color(red: u8, green: u8, blue: u8, alpha: f32) -> Color {
        Color {
            red,
            green,
            blue,
            alpha,
        }
    }

    #[test]
    fn parses_hexadecimal_notations() {
        assert_eq!(parse("#28a745"), Some(color(0x28, 0xa7, 0x45, 1.0)));
        assert_eq!(parse("#fff"), Some(color(255, 255, 255, 1.0)));
        assert_eq!(parse("#00000000"), Some(color(0, 0, 0, 0.0)));
    }

    #[test]
    fn parses_functional_notations() {
        assert_eq!(
            parse("rgba(3, 102, 214, 0.14)"),
            Some(color(3, 102, 214, 0.14))
        );
        assert_eq!(parse("rgb(236, 236, 236)"), Some(color(236, 236, 236, 1.0)));
        assert_eq!(
            parse("rgb(125, 125, 125, 0.5)"),
            Some(color(125, 125, 125, 0.5))
        );
        assert_eq!(
            parse("hsla(210, 18%, 87%, 1)"),
            Some(color(216, 222, 228, 1.0))
        );
    }

    #[test]
    fn parses_keywords() {
        assert_eq!(parse("black"), Some(color(0, 0, 0, 1.0)));
        assert_eq!(parse("transparent"), Some(color(0, 0, 0, 0.0)));
    }

    #[test]
    fn rejects_composite_values() {
        assert_eq!(parse("1px solid #fff"), None);
        assert_eq!(parse("linear-gradient(rgba(0, 0, 0, 0), #fff)"), None);
        assert_eq!(parse("0 2px 7px rgba(71, 83, 95, 0.19)"), None);
    }
}
