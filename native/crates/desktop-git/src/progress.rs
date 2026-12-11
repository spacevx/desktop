mod line;

use std::sync::LazyLock;

use regex::Regex;

pub use line::{GitProgressInfo, parse_progress_line};

use crate::GitCommand;

const CONTROL_SEQUENCE: &str = "[\\x1b\\x9b][\\[\\]()#;?]*(?:(?:(?:(?:;[-a-zA-Z\\d/#&.:=?%@~_]+)*|[a-zA-Z\\d]+(?:;[-a-zA-Z\\d/#&.:=?%@~_]*)*)?\\x07)|(?:(?:\\d{1,4}(?:;\\d{0,4})*)?[\\dA-PR-TZcf-nq-uy=><~]))";

static CONTROL_SEQUENCES: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(CONTROL_SEQUENCE).ok());

fn without_control_sequences(line: &str) -> String {
    CONTROL_SEQUENCES.as_ref().map_or_else(
        || line.to_owned(),
        |pattern| pattern.replace_all(line, "").into_owned(),
    )
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProgressStepWeight {
    pub title: &'static str,
    pub weight: f64,
}

const fn step(title: &'static str, weight: f64) -> ProgressStepWeight {
    ProgressStepWeight { title, weight }
}

pub const CHECKOUT_STEPS: &[ProgressStepWeight] = &[step("Checking out files", 1.0)];
pub const CLONE_STEPS: &[ProgressStepWeight] = &[
    step("remote: Compressing objects", 0.1),
    step("Receiving objects", 0.6),
    step("Resolving deltas", 0.1),
    step("Checking out files", 0.2),
];
pub const FETCH_STEPS: &[ProgressStepWeight] = &[
    step("remote: Compressing objects", 0.1),
    step("Receiving objects", 0.7),
    step("Resolving deltas", 0.2),
];
pub const PULL_STEPS: &[ProgressStepWeight] = &[
    step("remote: Compressing objects", 0.1),
    step("Receiving objects", 0.7),
    step("Resolving deltas", 0.15),
    step("Checking out files", 0.15),
];
pub const PUSH_STEPS: &[ProgressStepWeight] = &[
    step("Compressing objects", 0.2),
    step("Writing objects", 0.7),
    step("remote: Resolving deltas", 0.1),
];
pub const REVERT_STEPS: &[ProgressStepWeight] = &[step("", 0.0)];

#[derive(Clone, Debug, PartialEq)]
pub enum GitProgressEvent {
    Progress {
        percent: f64,
        details: GitProgressInfo,
    },
    Context {
        percent: f64,
        text: String,
    },
}

impl GitProgressEvent {
    pub const fn percent(&self) -> f64 {
        match self {
            Self::Progress { percent, .. } | Self::Context { percent, .. } => *percent,
        }
    }
}

#[derive(Clone, Debug)]
pub struct GitProgressParser {
    steps: Vec<ProgressStepWeight>,
    step_index: usize,
    last_percent: f64,
}

impl GitProgressParser {
    pub fn new(steps: &[ProgressStepWeight]) -> Self {
        let total_weight: f64 = steps.iter().map(|step| step.weight).sum();
        let normalized = |weight: f64| {
            if total_weight > 0.0 {
                weight / total_weight
            } else {
                0.0
            }
        };
        Self {
            steps: steps
                .iter()
                .map(|step| ProgressStepWeight {
                    title: step.title,
                    weight: normalized(step.weight),
                })
                .collect(),
            step_index: 0,
            last_percent: 0.0,
        }
    }

    pub fn parse(&mut self, line: &str) -> GitProgressEvent {
        let text = without_control_sequences(line);
        let Some(details) = parse_progress_line(&text) else {
            return self.context(text);
        };
        let mut percent = 0.0;
        for (index, step) in self.steps.iter().enumerate() {
            if index >= self.step_index && details.title == step.title {
                percent += step.weight * details.fraction();
                self.step_index = index;
                self.last_percent = percent;
                return GitProgressEvent::Progress { percent, details };
            }
            percent += step.weight;
        }
        self.context(text)
    }

    const fn context(&self, text: String) -> GitProgressEvent {
        GitProgressEvent::Context {
            percent: self.last_percent,
            text,
        }
    }
}

impl GitCommand {
    #[must_use]
    pub fn on_progress(
        self,
        mut parser: GitProgressParser,
        mut listener: impl FnMut(GitProgressEvent) + Send + 'static,
    ) -> Self {
        self.on_stderr_line(move |line| listener(parser.parse(line)))
    }
}

#[cfg(test)]
mod tests {
    use super::{GitProgressEvent, GitProgressParser, ProgressStepWeight, step};

    const TWO_STEPS: &[ProgressStepWeight] = &[
        step("remote: Compressing objects", 0.5),
        step("Receiving objects", 0.5),
    ];
    const RECEIVING: &str = "Receiving objects:  99% (166741/167587), 267.24 MiB | 2.40 MiB/s";

    #[test]
    fn parses_progress_with_one_step() {
        let mut parser = GitProgressParser::new(&[step("remote: Compressing objects", 1.0)]);
        let event = parser.parse("remote: Compressing objects:  72% (16/22)");
        assert!((event.percent() - 16.0 / 22.0).abs() < f64::EPSILON);
    }

    #[test]
    fn parses_progress_with_several_steps_in_order() {
        let mut parser = GitProgressParser::new(TWO_STEPS);
        let first = parser.parse("\u{1b}[Kremote: Compressing objects:  72% (16/22)");
        assert!(matches!(first, GitProgressEvent::Progress { .. }));
        assert!((first.percent() - 16.0 / 22.0 / 2.0).abs() < f64::EPSILON);

        let second = parser.parse(RECEIVING);
        assert!(matches!(second, GitProgressEvent::Progress { .. }));
        assert!((second.percent() - (0.5 + 166_741.0 / 167_587.0 / 2.0)).abs() < f64::EPSILON);

        let out_of_order = parser.parse("remote: Compressing objects:  72% (16/22)");
        assert!(matches!(out_of_order, GitProgressEvent::Context { .. }));
        assert!((out_of_order.percent() - second.percent()).abs() < f64::EPSILON);
    }

    #[test]
    fn reports_other_lines_as_context() {
        let mut parser = GitProgressParser::new(&[]);
        let event = parser.parse("From github.com:desktop/desktop");
        assert_eq!(
            event,
            GitProgressEvent::Context {
                percent: 0.0,
                text: "From github.com:desktop/desktop".to_owned()
            }
        );
    }
}
