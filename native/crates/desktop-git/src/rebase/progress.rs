use desktop_models::{CommitOneLine, MultiCommitOperationProgress, ProgressStep};

const REBASING_PREFIX: &str = "Rebasing (";
const REBASING_SUFFIX: char = ')';
const COUNT_SEPARATOR: char = '/';
const PERCENT: f64 = 100.0;

pub type RebaseProgressCallback = Box<dyn FnMut(MultiCommitOperationProgress) + Send>;

pub fn format_rebase_value(value: f64) -> f64 {
    (value.clamp(0.0, 1.0) * PERCENT).round() / PERCENT
}

fn ratio(position: usize, total: usize) -> Option<f64> {
    let position = f64::from(u32::try_from(position).ok()?);
    let total = f64::from(u32::try_from(total).ok()?);
    Some(position / total)
}

pub fn multi_commit_progress(
    position: usize,
    total_commit_count: usize,
    current_commit_summary: String,
) -> MultiCommitOperationProgress {
    let value = ratio(position, total_commit_count).map_or(0.0, format_rebase_value);
    MultiCommitOperationProgress {
        step: ProgressStep {
            value,
            title: None,
            description: None,
        },
        current_commit_summary,
        position,
        total_commit_count,
    }
}

pub(crate) fn parse_rebasing_line(line: &str) -> Option<(usize, usize)> {
    let counts = line
        .strip_prefix(REBASING_PREFIX)?
        .strip_suffix(REBASING_SUFFIX)?;
    let (position, total) = counts.split_once(COUNT_SEPARATOR)?;
    let is_digits = |text: &str| !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
    if !is_digits(position) || !is_digits(total) {
        return None;
    }
    Some((position.parse().ok()?, total.parse().ok()?))
}

pub(crate) struct RebaseProgressParser {
    commits: Vec<CommitOneLine>,
}

impl RebaseProgressParser {
    pub(crate) const fn new(commits: Vec<CommitOneLine>) -> Self {
        Self { commits }
    }

    pub(crate) fn parse(&self, line: &str) -> Option<MultiCommitOperationProgress> {
        let (position, total) = parse_rebasing_line(line)?;
        let summary = position
            .checked_sub(1)
            .and_then(|index| self.commits.get(index))
            .map_or_else(String::new, |commit| commit.summary.clone());
        Some(multi_commit_progress(position, total, summary))
    }
}

#[cfg(test)]
mod tests {
    use desktop_models::{CommitOneLine, CommitSha};

    use super::{RebaseProgressParser, format_rebase_value, parse_rebasing_line};

    fn commit(summary: &str) -> CommitOneLine {
        CommitOneLine {
            sha: CommitSha::new("0123456789012345678901234567890123456789").unwrap(),
            summary: summary.to_owned(),
        }
    }

    #[test]
    fn rounds_and_clamps_the_progress_value() {
        assert!((format_rebase_value(1.0 / 3.0) - 0.33).abs() < f64::EPSILON);
        assert!((format_rebase_value(2.0 / 3.0) - 0.67).abs() < f64::EPSILON);
        assert!((format_rebase_value(1.5) - 1.0).abs() < f64::EPSILON);
        assert!(format_rebase_value(-0.2).abs() < f64::EPSILON);
    }

    #[test]
    fn reads_the_position_of_each_applied_commit() {
        assert_eq!(parse_rebasing_line("Rebasing (1/3)"), Some((1, 3)));
        assert_eq!(parse_rebasing_line("Rebasing (12/40)"), Some((12, 40)));
        assert_eq!(parse_rebasing_line("Rebasing (1/3) extra"), None);
        assert_eq!(parse_rebasing_line("Rebasing (a/3)"), None);
        assert_eq!(parse_rebasing_line("Rebasing (/3)"), None);
        assert_eq!(
            parse_rebasing_line("Successfully rebased and updated refs/heads/feature."),
            None
        );
    }

    #[test]
    fn names_the_commit_being_applied() {
        let parser = RebaseProgressParser::new(vec![commit("First"), commit("Second")]);
        let progress = parser.parse("Rebasing (2/2)").unwrap();
        assert_eq!(progress.position, 2);
        assert_eq!(progress.total_commit_count, 2);
        assert_eq!(progress.current_commit_summary, "Second");
        assert!((progress.step.value - 1.0).abs() < f64::EPSILON);
        let beyond = parser.parse("Rebasing (3/4)").unwrap();
        assert_eq!(beyond.current_commit_summary, "");
        assert!((beyond.step.value - 0.75).abs() < f64::EPSILON);
    }
}
