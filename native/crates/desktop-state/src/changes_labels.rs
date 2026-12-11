const GROUP_SIZE: usize = 3;
const GROUP_SEPARATOR: char = ',';
const COMPACT_BASE: u64 = 1000;
const COMPACT_UNITS: [&str; 4] = ["k", "m", "b", "t"];
const SINGLE_DIGIT_LIMIT: u64 = 10;

fn format_number(value: usize) -> String {
    let digits = value.to_string();
    let mut formatted = String::with_capacity(digits.len() + digits.len() / GROUP_SIZE);
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(GROUP_SIZE) {
            formatted.push(GROUP_SEPARATOR);
        }
        formatted.push(digit);
    }
    formatted
}

fn plural(count: usize) -> &'static str {
    if count == 1 { "" } else { "s" }
}

fn rounded_quotient(value: u64, divisor: u64) -> u64 {
    value.saturating_add(divisor / 2) / divisor
}

fn format_compact_number(value: usize) -> String {
    let value = u64::try_from(value).unwrap_or(u64::MAX);
    let mut divisor = 1;
    let mut unit = "";
    for candidate in COMPACT_UNITS {
        if value / divisor < COMPACT_BASE {
            break;
        }
        divisor *= COMPACT_BASE;
        unit = candidate;
    }
    if divisor == 1 {
        return value.to_string();
    }
    if value / divisor >= SINGLE_DIGIT_LIMIT {
        return format!("{}{unit}", rounded_quotient(value, divisor));
    }
    let tenths = rounded_quotient(value.saturating_mul(SINGLE_DIGIT_LIMIT), divisor);
    let whole = tenths / SINGLE_DIGIT_LIMIT;
    match tenths % SINGLE_DIGIT_LIMIT {
        0 => format!("{whole}{unit}"),
        fraction => format!("{whole}.{fraction}{unit}"),
    }
}

pub fn changed_files_label(count: usize) -> String {
    format!("{} changed file{}", format_number(count), plural(count))
}

pub fn filtered_changed_files_label(visible: usize, total: usize) -> String {
    if visible == total {
        return changed_files_label(total);
    }
    format!(
        "{} of {}",
        format_number(visible),
        changed_files_label(total)
    )
}

pub fn hidden_changes_link_label(count: usize) -> String {
    format!(
        "Adjust the filters to see all {} changes",
        format_number(count)
    )
}

pub fn changed_files_counter(count: usize) -> Option<String> {
    (count > 0).then(|| format_compact_number(count))
}

#[cfg(test)]
mod tests {
    use super::{
        changed_files_counter, changed_files_label, filtered_changed_files_label,
        format_compact_number, format_number, hidden_changes_link_label, plural,
    };

    #[test]
    fn labels_a_filtered_list() {
        assert_eq!(filtered_changed_files_label(3, 3), "3 changed files");
        assert_eq!(filtered_changed_files_label(2, 7), "2 of 7 changed files");
        assert_eq!(filtered_changed_files_label(0, 1), "0 of 1 changed file");
        assert_eq!(
            hidden_changes_link_label(1200),
            "Adjust the filters to see all 1,200 changes"
        );
    }

    #[test]
    fn labels_the_number_of_changed_files() {
        assert_eq!(changed_files_label(0), "0 changed files");
        assert_eq!(changed_files_label(1), "1 changed file");
        assert_eq!(changed_files_label(1500), "1,500 changed files");
    }

    #[test]
    fn hides_the_counter_without_changes() {
        assert_eq!(changed_files_counter(0), None);
        assert_eq!(changed_files_counter(8).as_deref(), Some("8"));
        assert_eq!(changed_files_counter(1500).as_deref(), Some("1.5k"));
    }

    #[test]
    fn groups_thousands() {
        assert_eq!(format_number(0), "0");
        assert_eq!(format_number(999), "999");
        assert_eq!(format_number(1000), "1,000");
        assert_eq!(format_number(1_234_567), "1,234,567");
    }

    #[test]
    fn pluralizes_everything_but_one() {
        assert_eq!(plural(0), "s");
        assert_eq!(plural(1), "");
        assert_eq!(plural(2), "s");
    }

    #[test]
    fn leaves_small_numbers_as_they_are() {
        assert_eq!(format_compact_number(0), "0");
        assert_eq!(format_compact_number(7), "7");
        assert_eq!(format_compact_number(999), "999");
    }

    #[test]
    fn keeps_one_decimal_below_ten_units() {
        assert_eq!(format_compact_number(1000), "1k");
        assert_eq!(format_compact_number(1234), "1.2k");
        assert_eq!(format_compact_number(1250), "1.3k");
        assert_eq!(format_compact_number(9960), "10k");
    }

    #[test]
    fn drops_decimals_from_ten_units() {
        assert_eq!(format_compact_number(12_345), "12k");
        assert_eq!(format_compact_number(12_500), "13k");
        assert_eq!(format_compact_number(2_500_000), "2.5m");
        assert_eq!(format_compact_number(3_000_000_000), "3b");
    }
}
