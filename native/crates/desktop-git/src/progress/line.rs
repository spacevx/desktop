const TITLE_SEPARATOR: &str = ": ";
const PART_SEPARATOR: &str = ", ";
const DONE_MARKER: &str = "done.";
const MAXIMUM_PERCENT_DIGITS: usize = 3;
const HIGH_WORD_SCALE: f64 = 4_294_967_296.0;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GitProgressInfo {
    pub title: String,
    pub value: u64,
    pub total: Option<u64>,
    pub percent: Option<u64>,
    pub is_done: bool,
    pub text: String,
}

impl GitProgressInfo {
    pub(crate) fn fraction(&self) -> f64 {
        match self.total {
            Some(total) if total > 0 => approximate(self.value) / approximate(total),
            Some(_) | None => 0.0,
        }
    }
}

fn approximate(value: u64) -> f64 {
    let high = u32::try_from(value >> u32::BITS).unwrap_or(u32::MAX);
    let low = u32::try_from(value & u64::from(u32::MAX)).unwrap_or(u32::MAX);
    f64::from(high) * HIGH_WORD_SCALE + f64::from(low)
}

fn digits(text: &str) -> Option<u64> {
    let is_number = !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
    is_number.then(|| text.parse().ok()).flatten()
}

fn parse_percentage(text: &str) -> Option<(u64, u64, u64)> {
    let (percent, counts) = text.split_once("% (")?;
    let (value, total) = counts.strip_suffix(')')?.split_once('/')?;
    if percent.len() > MAXIMUM_PERCENT_DIGITS {
        return None;
    }
    Some((digits(percent)?, digits(value)?, digits(total)?))
}

fn split_title(line: &str) -> Option<(&str, String)> {
    match line.rfind(TITLE_SEPARATOR) {
        Some(0) => None,
        Some(index) => {
            let (title, rest) = line.split_at_checked(index)?;
            Some((title, rest.strip_prefix(TITLE_SEPARATOR)?.to_owned()))
        }
        None => Some(("", line.chars().skip(TITLE_SEPARATOR.len()).collect())),
    }
}

pub fn parse_progress_line(line: &str) -> Option<GitProgressInfo> {
    let (title, progress_text) = split_title(line)?;
    let progress_text = progress_text.trim();
    if progress_text.is_empty() {
        return None;
    }
    let mut parts = progress_text.split(PART_SEPARATOR);
    let first = parts.next()?;
    let (value, total, percent) = if let Some(value) = digits(first) {
        (value, None, None)
    } else {
        let (percent, value, total) = parse_percentage(first)?;
        (value, Some(total), Some(percent))
    };
    Some(GitProgressInfo {
        title: title.to_owned(),
        value,
        total,
        percent,
        is_done: parts.any(|part| part == DONE_MARKER),
        text: line.to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::{GitProgressInfo, parse_progress_line};

    fn info(
        text: &str,
        title: &str,
        value: u64,
        total: Option<(u64, u64)>,
        is_done: bool,
    ) -> GitProgressInfo {
        GitProgressInfo {
            title: title.to_owned(),
            value,
            total: total.map(|(_, total)| total),
            percent: total.map(|(percent, _)| percent),
            is_done,
            text: text.to_owned(),
        }
    }

    #[test]
    fn parses_progress_without_a_total() {
        for (line, is_done) in [
            ("remote: Counting objects: 167587", false),
            ("remote: Counting objects: 167587, done.", true),
        ] {
            assert_eq!(
                parse_progress_line(line),
                Some(info(
                    line,
                    "remote: Counting objects",
                    167_587,
                    None,
                    is_done
                ))
            );
        }
    }

    #[test]
    fn parses_progress_with_a_total() {
        let line = "remote: Compressing objects:  72% (16/22)";
        assert_eq!(
            parse_progress_line(line),
            Some(info(
                line,
                "remote: Compressing objects",
                16,
                Some((72, 22)),
                false
            ))
        );
        let line = "remote: Compressing objects: 100% (22/22), done.";
        assert_eq!(
            parse_progress_line(line),
            Some(info(
                line,
                "remote: Compressing objects",
                22,
                Some((100, 22)),
                true
            ))
        );
    }

    #[test]
    fn parses_progress_with_throughput() {
        let line = "Receiving objects:  99% (166741/167587), 267.24 MiB | 2.40 MiB/s";
        assert_eq!(
            parse_progress_line(line),
            Some(info(
                line,
                "Receiving objects",
                166_741,
                Some((99, 167_587)),
                false
            ))
        );
        let line = "Receiving objects: 100% (167587/167587), 279.67 MiB | 2.43 MiB/s, done.";
        assert_eq!(
            parse_progress_line(line),
            Some(info(
                line,
                "Receiving objects",
                167_587,
                Some((100, 167_587)),
                true
            ))
        );
    }

    #[test]
    fn ignores_lines_that_are_not_progress() {
        let line =
            "remote: Total 167587 (delta 19), reused 11 (delta 11), pack-reused 167554         ";
        assert_eq!(parse_progress_line(line), None);
        assert_eq!(parse_progress_line(": 12"), None);
        assert_eq!(parse_progress_line(""), None);
    }
}
