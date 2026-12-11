use desktop_models::{CommitOneLine, MultiCommitOperationProgress, ProgressStep};

use crate::{GitCommand, core::process::LineSplitter};

pub type CherryPickProgressCallback = Box<dyn FnMut(MultiCommitOperationProgress) + Send>;

const PERCENT: f64 = 100.0;

pub(crate) fn rounded_fraction(position: usize, total: usize) -> f64 {
    let (Ok(position), Ok(total)) = (u32::try_from(position), u32::try_from(total)) else {
        return 0.0;
    };
    if total == 0 {
        return 0.0;
    }
    (f64::from(position) / f64::from(total) * PERCENT).round() / PERCENT
}

pub(crate) fn operation_progress(
    position: usize,
    total: usize,
    summary: String,
) -> MultiCommitOperationProgress {
    MultiCommitOperationProgress {
        step: ProgressStep {
            value: rounded_fraction(position, total),
            title: None,
            description: None,
        },
        current_commit_summary: summary,
        position,
        total_commit_count: total,
    }
}

fn is_picked_commit_line(line: &str) -> bool {
    let Some(rest) = line.strip_prefix('[') else {
        return false;
    };
    rest.rfind(']')
        .and_then(|end| rest.get(..end))
        .is_some_and(|inside| inside.contains(char::is_whitespace))
}

pub(crate) struct CherryPickProgressParser {
    commits: Vec<CommitOneLine>,
    count: usize,
}

impl CherryPickProgressParser {
    pub(crate) const fn new(commits: Vec<CommitOneLine>, count: usize) -> Self {
        Self { commits, count }
    }

    pub(crate) fn parse(&mut self, line: &str) -> Option<MultiCommitOperationProgress> {
        if !is_picked_commit_line(line) {
            return None;
        }
        self.count += 1;
        let summary = self
            .count
            .checked_sub(1)
            .and_then(|index| self.commits.get(index))
            .map_or_else(String::new, |commit| commit.summary.clone());
        Some(operation_progress(self.count, self.commits.len(), summary))
    }
}

pub(crate) fn with_progress(
    command: GitCommand,
    commits: Vec<CommitOneLine>,
    count: usize,
    callback: Option<CherryPickProgressCallback>,
) -> GitCommand {
    let Some(mut callback) = callback else {
        return command;
    };
    let mut parser = CherryPickProgressParser::new(commits, count);
    let mut splitter = LineSplitter::default();
    command.on_output(move |chunk| {
        splitter.push(chunk, &mut |line| {
            if let Some(progress) = parser.parse(line) {
                callback(progress);
            }
        });
    })
}

#[cfg(test)]
mod tests {
    use desktop_models::{CommitOneLine, CommitSha};

    use super::{CherryPickProgressParser, is_picked_commit_line, rounded_fraction};

    fn commit(summary: &str) -> CommitOneLine {
        CommitOneLine {
            sha: CommitSha::new("abcdef1").unwrap(),
            summary: summary.to_owned(),
        }
    }

    #[test]
    fn recognizes_the_first_line_of_a_picked_commit() {
        assert!(is_picked_commit_line("[target-branch 1a2b3c4] Feature"));
        assert!(is_picked_commit_line("[detached HEAD 1a2b3c4] Feature"));
        assert!(!is_picked_commit_line(" Date: Mon Jan 1 00:00:00 2024"));
        assert!(!is_picked_commit_line(" 1 file changed, 1 insertion(+)"));
        assert!(!is_picked_commit_line("[nospace]"));
        assert!(!is_picked_commit_line("[unterminated line"));
    }

    #[test]
    fn rounds_the_progress_to_two_decimals() {
        assert!((rounded_fraction(1, 3) - 0.33).abs() < f64::EPSILON);
        assert!((rounded_fraction(2, 3) - 0.67).abs() < f64::EPSILON);
        assert!((rounded_fraction(3, 3) - 1.0).abs() < f64::EPSILON);
        assert!(rounded_fraction(1, 0).abs() < f64::EPSILON);
    }

    #[test]
    fn counts_from_the_commits_already_picked() {
        let commits = vec![commit("one"), commit("two"), commit("three")];
        let mut parser = CherryPickProgressParser::new(commits, 1);
        assert_eq!(parser.parse("hint: something"), None);
        let progress = parser.parse("[main 1a2b3c4] two").unwrap();
        assert_eq!(progress.position, 2);
        assert_eq!(progress.total_commit_count, 3);
        assert_eq!(progress.current_commit_summary, "two");
        let progress = parser.parse("[main 5d6e7f8] three").unwrap();
        assert_eq!(progress.position, 3);
        assert!((progress.step.value - 1.0).abs() < f64::EPSILON);
        let overflow = parser.parse("[main 9a8b7c6] extra").unwrap();
        assert_eq!(overflow.current_commit_summary, "");
    }
}
