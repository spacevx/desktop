use desktop_models::ProgressStep;

use crate::GitProgressEvent;

const OBJECT_COUNT_PREFIX: &str = "remote: Counting objects";

pub(crate) fn initial_step(title: &str) -> ProgressStep {
    ProgressStep {
        value: 0.0,
        title: Some(title.to_owned()),
        description: None,
    }
}

pub(crate) fn step_for_event(title: &str, event: GitProgressEvent) -> ProgressStep {
    let (value, description) = match event {
        GitProgressEvent::Progress { percent, details } => (percent, details.text),
        GitProgressEvent::Context { percent, text } => (percent, text),
    };
    ProgressStep {
        value,
        title: Some(title.to_owned()),
        description: Some(description),
    }
}

pub(crate) fn is_ref_update_output(event: &GitProgressEvent) -> bool {
    match event {
        GitProgressEvent::Progress { .. } => false,
        GitProgressEvent::Context { text, .. } => !text.starts_with(OBJECT_COUNT_PREFIX),
    }
}

#[cfg(test)]
mod tests {
    use super::{initial_step, is_ref_update_output, step_for_event};
    use crate::{FETCH_STEPS, GitProgressParser};

    #[test]
    fn starts_without_a_description() {
        let step = initial_step("Fetching origin");
        assert_eq!(step.title.as_deref(), Some("Fetching origin"));
        assert_eq!(step.description, None);
        assert!(step.value.abs() < f64::EPSILON);
    }

    #[test]
    fn describes_progress_with_the_line_git_printed() {
        let mut parser = GitProgressParser::new(FETCH_STEPS);
        let line = "Receiving objects:  50% (1/2)";
        let event = parser.parse(line);
        assert!(!is_ref_update_output(&event));
        let step = step_for_event("Fetching origin", event);
        assert_eq!(step.description.as_deref(), Some(line));
        assert!((step.value - 0.45).abs() < 1e-9);
    }

    #[test]
    fn keeps_only_object_counts_among_other_output() {
        let mut parser = GitProgressParser::new(FETCH_STEPS);
        let counting = parser.parse("remote: Counting objects: 3, done.");
        let reference = parser.parse(" * [new branch]      main       -> origin/main");
        assert!(is_ref_update_output(&reference));
        assert!(!is_ref_update_output(&counting));
    }
}
