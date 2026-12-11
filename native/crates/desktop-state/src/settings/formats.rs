#[derive(Debug, PartialEq, Eq)]
pub struct FormatOption {
    pub pattern: &'static str,
    pub example: &'static str,
}

impl FormatOption {
    pub fn label(&self) -> String {
        format!("{} ({})", self.example, self.pattern)
    }
}

const fn option(pattern: &'static str, example: &'static str) -> FormatOption {
    FormatOption { pattern, example }
}

pub static DATE_FORMATS: [FormatOption; 16] = [
    option("MMM d, yyyy", "Oct 19, 2017"),
    option("MMMM do, yyyy", "October 19th, 2017"),
    option("MM/dd/yyyy", "10/19/2017"),
    option("dd/MM/yyyy", "19/10/2017"),
    option("dd-MM-yyyy", "19-10-2017"),
    option("dd.MM.yyyy", "19.10.2017"),
    option("yyyy/MM/dd", "2017/10/19"),
    option("yyyy-MM-dd", "2017-10-19"),
    option("yyyy.MM.dd", "2017.10.19"),
    option("MM/dd/yy", "10/19/17"),
    option("dd/MM/yy", "19/10/17"),
    option("dd-MM-yy", "19-10-17"),
    option("dd.MM.yy", "19.10.17"),
    option("yy/MM/dd", "17/10/19"),
    option("yy-MM-dd", "17-10-19"),
    option("yy.MM.dd", "17.10.19"),
];

pub static TIME_FORMATS: [FormatOption; 8] = [
    option("HH:mm:ss", "14:30:45"),
    option("HH.mm.ss", "14.30.45"),
    option("HH:mm", "14:30"),
    option("HH.mm", "14.30"),
    option("h:mm:ss aaa", "2:30:45 pm"),
    option("h.mm.ss aaa", "2.30.45 pm"),
    option("h:mm aaa", "2:30 pm"),
    option("h.mm aaa", "2.30 pm"),
];

#[derive(Debug, PartialEq, Eq)]
pub struct NumberFormat {
    pub key: &'static str,
    pub thousands_separator: &'static str,
    pub decimal_separator: &'static str,
}

impl NumberFormat {
    pub fn example(&self) -> String {
        let integer = "1234567";
        let mut grouped = String::with_capacity(integer.len() * 2);
        for (index, digit) in integer.chars().enumerate() {
            let remaining = integer.len() - index;
            if index > 0 && remaining.is_multiple_of(3) {
                grouped.push_str(self.thousands_separator);
            }
            grouped.push(digit);
        }
        format!("{grouped}{}89", self.decimal_separator)
    }
}

const fn number(
    key: &'static str,
    thousands_separator: &'static str,
    decimal_separator: &'static str,
) -> NumberFormat {
    NumberFormat {
        key,
        thousands_separator,
        decimal_separator,
    }
}

pub static NUMBER_FORMATS: [NumberFormat; 6] = [
    number("|.", "", "."),
    number("|,", "", ","),
    number(",|.", ",", "."),
    number(".|,", ".", ","),
    number(" |.", " ", "."),
    number(" |,", " ", ","),
];

pub const DEFAULT_DATE_FORMAT: &str = "MMM d, yyyy";
pub const DEFAULT_TIME_FORMAT: &str = "h:mm aaa";
pub const DEFAULT_NUMBER_FORMAT: &str = "|.";

pub(crate) fn date_format(pattern: &str) -> Option<&'static str> {
    DATE_FORMATS
        .iter()
        .find(|format| format.pattern == pattern)
        .map(|format| format.pattern)
}

pub(crate) fn time_format(pattern: &str) -> Option<&'static str> {
    TIME_FORMATS
        .iter()
        .find(|format| format.pattern == pattern)
        .map(|format| format.pattern)
}

pub(crate) fn number_format(key: &str) -> Option<&'static str> {
    NUMBER_FORMATS
        .iter()
        .find(|format| format.key == key)
        .map(|format| format.key)
}
