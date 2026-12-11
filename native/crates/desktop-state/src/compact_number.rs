const BASE: u64 = 1000;
const UNITS: [&str; 5] = ["", "k", "m", "b", "t"];
const THOUSANDS_SEPARATOR: char = ',';

fn grouped(value: u64) -> String {
    let digits = value.to_string();
    let mut text = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            text.push(THOUSANDS_SEPARATOR);
        }
        text.push(digit);
    }
    text
}

fn unit_for(value: u64) -> (u64, &'static str) {
    let mut divisor: u64 = 1;
    let mut suffix = "";
    for unit in UNITS {
        suffix = unit;
        match divisor.checked_mul(BASE) {
            Some(next) if value >= next => divisor = next,
            Some(_) | None => break,
        }
    }
    (divisor, suffix)
}

pub fn format_compact_number(value: u32) -> String {
    let value = u64::from(value);
    if value < BASE {
        return value.to_string();
    }
    let (divisor, suffix) = unit_for(value);
    if value / divisor >= 10 {
        let whole = (value + divisor / 2) / divisor;
        return format!("{}{suffix}", grouped(whole));
    }
    let tenths = (value * 10 + divisor / 2) / divisor;
    match (tenths / 10, tenths % 10) {
        (whole, 0) => format!("{whole}{suffix}"),
        (whole, fraction) => format!("{whole}.{fraction}{suffix}"),
    }
}

#[cfg(test)]
mod tests {
    use super::format_compact_number;

    #[test]
    fn keeps_small_numbers_as_they_are() {
        assert_eq!(format_compact_number(0), "0");
        assert_eq!(format_compact_number(7), "7");
        assert_eq!(format_compact_number(999), "999");
    }

    #[test]
    fn shows_one_decimal_below_ten_units() {
        assert_eq!(format_compact_number(1000), "1k");
        assert_eq!(format_compact_number(1500), "1.5k");
        assert_eq!(format_compact_number(1234), "1.2k");
        assert_eq!(format_compact_number(9949), "9.9k");
        assert_eq!(format_compact_number(9960), "10k");
    }

    #[test]
    fn drops_decimals_from_ten_units() {
        assert_eq!(format_compact_number(12_345), "12k");
        assert_eq!(format_compact_number(12_500), "13k");
        assert_eq!(format_compact_number(999_999), "1,000k");
        assert_eq!(format_compact_number(2_500_000), "2.5m");
        assert_eq!(format_compact_number(u32::MAX), "4.3b");
    }
}
