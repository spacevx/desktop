const INFINITY: &str = "Infinity";
const NEGATIVE_INFINITY: &str = "-Infinity";
const BYTE_ORDER_MARK: char = '\u{feff}';
const RADIX: u32 = 10;

fn without_leading_whitespace(text: &str) -> &str {
    text.trim_start_matches(|character: char| {
        character.is_whitespace() || character == BYTE_ORDER_MARK
    })
}

fn split_sign(text: &str) -> (bool, &str) {
    if let Some(unsigned) = text.strip_prefix('-') {
        (true, unsigned)
    } else {
        (false, text.strip_prefix('+').unwrap_or(text))
    }
}

fn digit_count(bytes: &[u8]) -> usize {
    bytes
        .iter()
        .take_while(|byte| byte.is_ascii_digit())
        .count()
}

fn digit_count_from(bytes: &[u8], start: usize) -> usize {
    bytes.get(start..).map_or(0, digit_count)
}

pub(crate) fn parse_integer(text: &str) -> Option<i64> {
    let (is_negative, unsigned) = split_sign(without_leading_whitespace(text));
    let mut value = None;
    for digit in unsigned
        .chars()
        .map_while(|character| character.to_digit(RADIX))
    {
        let shifted = value.unwrap_or(0_i64).checked_mul(i64::from(RADIX))?;
        let digit = i64::from(digit);
        value = Some(if is_negative {
            shifted.checked_sub(digit)?
        } else {
            shifted.checked_add(digit)?
        });
    }
    value
}

fn decimal_literal_length(bytes: &[u8]) -> Option<usize> {
    let integer_digits = digit_count(bytes);
    let mut length = integer_digits;
    let mut fraction_digits = 0;
    if bytes.get(length) == Some(&b'.') {
        fraction_digits = digit_count_from(bytes, length + 1);
        if integer_digits + fraction_digits > 0 {
            length += 1 + fraction_digits;
        }
    }
    if integer_digits + fraction_digits == 0 {
        return None;
    }
    if matches!(bytes.get(length), Some(b'e' | b'E')) {
        let sign_length = usize::from(matches!(bytes.get(length + 1), Some(b'+' | b'-')));
        let exponent_digits = digit_count_from(bytes, length + 1 + sign_length);
        if exponent_digits > 0 {
            length += 1 + sign_length + exponent_digits;
        }
    }
    Some(length)
}

pub(crate) fn parse_float(text: &str) -> Option<f64> {
    let (is_negative, unsigned) = split_sign(without_leading_whitespace(text));
    let magnitude = if unsigned.starts_with(INFINITY) {
        f64::INFINITY
    } else {
        let length = decimal_literal_length(unsigned.as_bytes())?;
        unsigned.get(..length)?.parse::<f64>().ok()?
    };
    Some(if is_negative { -magnitude } else { magnitude })
}

pub(crate) fn format_float(value: f64) -> String {
    if value == f64::INFINITY {
        INFINITY.to_owned()
    } else if value == f64::NEG_INFINITY {
        NEGATIVE_INFINITY.to_owned()
    } else {
        value.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::{format_float, parse_float, parse_integer};

    #[test]
    fn parses_integers_like_parse_int() {
        assert_eq!(parse_integer("12345"), Some(12_345));
        assert_eq!(parse_integer("0"), Some(0));
        assert_eq!(parse_integer("-42"), Some(-42));
        assert_eq!(parse_integer("+7"), Some(7));
        assert_eq!(parse_integer("  \t\n12"), Some(12));
        assert_eq!(parse_integer("12px"), Some(12));
        assert_eq!(parse_integer("12.9"), Some(12));
        assert_eq!(parse_integer("1e3"), Some(1));
        assert_eq!(parse_integer("007"), Some(7));
        assert_eq!(parse_integer("-0"), Some(0));
    }

    #[test]
    fn rejects_text_that_does_not_start_with_an_integer() {
        for text in [
            "",
            "blahblahblah",
            "-",
            "+",
            " ",
            ".5",
            "x12",
            "- 1",
            "--1",
            "Infinity",
        ] {
            assert_eq!(parse_integer(text), None, "{text:?}");
        }
    }

    #[test]
    fn rejects_integers_outside_the_signed_64_bit_range() {
        assert_eq!(parse_integer("9223372036854775807"), Some(i64::MAX));
        assert_eq!(parse_integer("-9223372036854775808"), Some(i64::MIN));
        assert_eq!(parse_integer("9223372036854775808"), None);
        assert_eq!(parse_integer("-9223372036854775809"), None);
    }

    #[test]
    fn parses_floats_like_parse_float() {
        assert_eq!(parse_float("1.5"), Some(1.5));
        assert_eq!(parse_float("-1.5"), Some(-1.5));
        assert_eq!(parse_float("+2"), Some(2.0));
        assert_eq!(parse_float("  3.25abc"), Some(3.25));
        assert_eq!(parse_float(".5"), Some(0.5));
        assert_eq!(parse_float("5."), Some(5.0));
        assert_eq!(parse_float("1.2.3"), Some(1.2));
        assert_eq!(parse_float("1e3"), Some(1000.0));
        assert_eq!(parse_float("1.e2"), Some(100.0));
        assert_eq!(parse_float("2E-2"), Some(0.02));
        assert_eq!(parse_float("1e"), Some(1.0));
        assert_eq!(parse_float("1e+"), Some(1.0));
        assert_eq!(parse_float("0"), Some(0.0));
        assert_eq!(parse_float("\u{feff}7"), Some(7.0));
    }

    #[test]
    fn parses_infinity_like_parse_float() {
        assert_eq!(parse_float("Infinity"), Some(f64::INFINITY));
        assert_eq!(parse_float("-Infinity"), Some(f64::NEG_INFINITY));
        assert_eq!(parse_float("Infinityx"), Some(f64::INFINITY));
        assert_eq!(parse_float("infinity"), None);
        assert_eq!(parse_float("inf"), None);
    }

    #[test]
    fn rejects_text_that_does_not_start_with_a_number() {
        for text in [
            "",
            "blahblahblah",
            "-",
            ".",
            "-.",
            "e5",
            "NaN",
            "nan",
            "abc1",
        ] {
            assert_eq!(parse_float(text), None, "{text:?}");
        }
    }

    #[test]
    fn formats_floats_so_that_they_parse_back() {
        assert_eq!(format_float(12_345.0), "12345");
        assert_eq!(format_float(0.1), "0.1");
        assert_eq!(format_float(-2.5), "-2.5");
        assert_eq!(format_float(f64::INFINITY), "Infinity");
        assert_eq!(format_float(f64::NEG_INFINITY), "-Infinity");
        assert_eq!(format_float(f64::NAN), "NaN");
        for value in [1e21, 1.5e-7, f64::MAX, f64::MIN_POSITIVE, f64::NEG_INFINITY] {
            assert_eq!(parse_float(&format_float(value)), Some(value));
        }
    }
}
