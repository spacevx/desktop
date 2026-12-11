const BASE: i128 = 1024;
const UNITS: [&str; 9] = ["B", "KiB", "MiB", "GiB", "TiB", "PiB", "EiB", "ZiB", "YiB"];
const HUNDRED: i128 = 100;
const TEN: i128 = 10;
const THOUSANDS_SEPARATOR: char = ',';
const NO_SIZE_DIFFERENCE: &str = "No size difference";
const INFINITE_PERCENTAGE: &str = "Infinity%";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SizeChangeKind {
    Grew,
    Shrank,
    Unchanged,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SizeChange {
    pub kind: SizeChangeKind,
    pub text: String,
}

fn grouped(value: i128) -> String {
    let digits = value.to_string();
    let count = digits.len();
    let mut text = String::with_capacity(count + count / 3);
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (count - index).is_multiple_of(3) {
            text.push(THOUSANDS_SEPARATOR);
        }
        text.push(digit);
    }
    text
}

fn rounded_quotient(numerator: i128, denominator: i128) -> i128 {
    (numerator * 2 + denominator).div_euclid(denominator * 2)
}

fn unit_of(magnitude: i128) -> (i128, &'static str) {
    let mut divisor: i128 = 1;
    let mut unit = UNITS[0];
    for candidate in UNITS {
        unit = candidate;
        match divisor.checked_mul(BASE) {
            Some(next) if magnitude >= next => divisor = next,
            Some(_) | None => break,
        }
    }
    (divisor, unit)
}

fn hundredths_text(hundredths: i128) -> String {
    let sign = if hundredths < 0 { "-" } else { "" };
    let magnitude = hundredths.abs();
    let whole = grouped(magnitude / HUNDRED);
    let fraction = magnitude % HUNDRED;
    if fraction == 0 {
        format!("{sign}{whole}")
    } else if fraction % TEN == 0 {
        format!("{sign}{whole}.{}", fraction / TEN)
    } else {
        format!("{sign}{whole}.{fraction:02}")
    }
}

pub fn format_bytes(bytes: i128) -> String {
    let (divisor, unit) = unit_of(bytes.abs());
    let hundredths = rounded_quotient(bytes * HUNDRED, divisor);
    format!("{} {unit}", hundredths_text(hundredths))
}

fn percentage(previous: i128, current: i128) -> String {
    if previous == 0 {
        return INFINITE_PERCENTAGE.to_owned();
    }
    format!("{}%", rounded_quotient(current * HUNDRED, previous).abs())
}

fn signed(value: usize) -> i128 {
    i128::try_from(value).unwrap_or(i128::MAX)
}

pub fn size_change(previous: usize, current: usize) -> SizeChange {
    let (previous, current) = (signed(previous), signed(current));
    let difference = current - previous;
    let kind = match difference.signum() {
        1 => SizeChangeKind::Grew,
        -1 => SizeChangeKind::Shrank,
        _ => SizeChangeKind::Unchanged,
    };
    let text = match kind {
        SizeChangeKind::Unchanged => NO_SIZE_DIFFERENCE.to_owned(),
        SizeChangeKind::Grew | SizeChangeKind::Shrank => {
            let sign = if difference > 0 { "+" } else { "" };
            format!(
                "{sign}{} ({})",
                format_bytes(difference),
                percentage(previous, current)
            )
        }
    };
    SizeChange { kind, text }
}

pub fn byte_count(bytes: usize) -> String {
    format_bytes(signed(bytes))
}

#[cfg(test)]
mod tests {
    use super::{SizeChange, SizeChangeKind, format_bytes, size_change};

    #[test]
    fn formats_small_sizes_in_bytes() {
        assert_eq!(format_bytes(0), "0 B");
        assert_eq!(format_bytes(999), "999 B");
        assert_eq!(format_bytes(1023), "1,023 B");
        assert_eq!(format_bytes(-43), "-43 B");
    }

    #[test]
    fn rounds_larger_sizes_to_two_decimals() {
        assert_eq!(format_bytes(1024), "1 KiB");
        assert_eq!(format_bytes(1536), "1.5 KiB");
        assert_eq!(format_bytes(1234), "1.21 KiB");
        assert_eq!(format_bytes(1_048_575), "1,024 KiB");
        assert_eq!(format_bytes(5 * 1024 * 1024), "5 MiB");
        assert_eq!(format_bytes(-2048), "-2 KiB");
        assert_eq!(format_bytes(-1536), "-1.5 KiB");
    }

    #[test]
    fn describes_the_size_change_between_two_images() {
        assert_eq!(
            size_change(1024, 1536),
            SizeChange {
                kind: SizeChangeKind::Grew,
                text: "+512 B (150%)".to_owned(),
            }
        );
        assert_eq!(
            size_change(4096, 1024),
            SizeChange {
                kind: SizeChangeKind::Shrank,
                text: "-3 KiB (25%)".to_owned(),
            }
        );
        assert_eq!(size_change(10, 10).text, "No size difference");
        assert_eq!(size_change(0, 10).text, "+10 B (Infinity%)");
    }
}
